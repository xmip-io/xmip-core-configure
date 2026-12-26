//! Party-owned connections. Only references to Secret material are resolved here.

use serde::{Deserialize, Serialize};
use xcore::Purpose;

use crate::{ConfiguredLocation, PartyConfiguration, PartyIdentity, XmipConfigurationDocument};

/// Direction relative to who establishes the connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Incoming,
    Outgoing,
    Both,
}

/// A reusable endpoint and the name of its Party identity's Secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    pub name: String,
    pub direction: Direction,
    pub transport: String,
    pub address: String,
    pub secret: String,
}

impl Connection {
    fn allows(&self, side: Purpose) -> bool {
        matches!(
            (self.direction, side),
            (Direction::Both, _)
                | (Direction::Incoming, Purpose::Receive)
                | (Direction::Outgoing, Purpose::Send)
        )
    }

    fn identity<'a>(
        &self,
        party: &'a PartyConfiguration,
        side: Purpose,
    ) -> Result<&'a PartyIdentity, String> {
        let mut choices = party
            .configured_for(side)
            .filter(|id| id.secret.as_ref() == Some(&self.secret));
        let error = || {
            format!(
                "Party '{}' connection '{}' needs one matching {} identity",
                party.name,
                self.name,
                side.word()
            )
        };
        let one = choices.next().ok_or_else(error)?;
        if !self.allows(side) || choices.next().is_some() {
            return Err(error());
        }
        // The receive gate checks Party and mechanism. Do not widen a selected
        // credential to others which the gate could not distinguish.
        if side == Purpose::Receive
            && party
                .configured_for(side)
                .any(|id| id.mechanism == one.mechanism && id != one)
        {
            return Err(error());
        }
        Ok(one)
    }
}

const EMBEDDED: &str = "Review the address for embedded credentials";

/// Refuse any user information in an address: who presents what is the
/// Party's to say, never the address's.
pub(crate) fn check_user(address: &str) -> Result<(), String> {
    let target = net::Target::parse(address).unwrap_or_else(|_| net::Target::bare(address));
    if target.user().is_some() {
        return Err(EMBEDDED.into());
    }
    Ok(())
}

/// The parameters an address carries, in its query and beside its path
/// (`;name=value`), each by its name as written; `None` where one gives a
/// value and no name, which is never said.
pub(crate) fn parameters(address: &str) -> impl Iterator<Item = Option<&str>> {
    let (address, _fragment) = address.split_once('#').unwrap_or((address, ""));
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    path.split([';', '&'])
        .skip(1)
        .filter(|part| part.contains('='))
        .chain(query.split([';', '&', '?']).filter(|part| !part.is_empty()))
        .map(|part| part.split_once('=').map(|(name, _)| name))
}

/// Whether a field's name says it holds a credential: for the cluster's own
/// fields, which no technology declares. A setting is held to its
/// declaration instead (`dependency::package`).
pub(crate) fn reserved(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().replace(['-', '_'], "").as_str(),
        "secret"
            | "password"
            | "passwd"
            | "passphrase"
            | "pwd"
            | "token"
            | "accesstoken"
            | "apikey"
            | "accountkey"
            | "privatekey"
            | "clientsecret"
            | "connectionstring"
            | "authorization"
    )
}

/// A Party's own endpoint, read where no transport's declaration is at hand
/// and never exported.
fn check_endpoint(address: &str) -> Result<(), String> {
    check_user(address)?;
    if parameters(address)
        .flatten()
        .any(|name| reserved(name) || matches!(name.to_ascii_lowercase().as_str(), "sig" | "key"))
    {
        return Err(EMBEDDED.into());
    }
    Ok(())
}

fn validate(party: &PartyConfiguration) -> Result<(), String> {
    let mut names = std::collections::HashSet::new();
    for entry in &party.connections {
        check_endpoint(&entry.address)?;
        if entry.name.trim().is_empty()
            || !names.insert(&entry.name)
            || entry.address.trim().is_empty()
            || entry.secret.trim().is_empty()
            || net::scheme_of(&entry.address) != entry.transport
        {
            return Err(format!(
                "invalid or duplicate connection '{}' on Party '{}'",
                entry.name, party.name
            ));
        }
        for side in [Purpose::Receive, Purpose::Send] {
            if entry.allows(side) {
                entry.identity(party, side)?;
            }
        }
    }
    Ok(())
}

fn find<'a>(party: &'a PartyConfiguration, name: &str) -> Result<&'a Connection, String> {
    party
        .connections
        .iter()
        .find(|item| item.name == name)
        .ok_or_else(|| format!("Party '{}' has no connection '{name}'", party.name))
}

/// Resolve again at presentation, after Send Port and Group inheritance.
///
/// # Errors
/// A scoped Party requires an explicit matching endpoint.
pub fn outgoing<'a>(
    party: &'a PartyConfiguration,
    location: &ConfiguredLocation,
) -> Result<Option<&'a PartyIdentity>, String> {
    let Some(name) = &location.connection else {
        if party.connections.iter().any(|e| e.allows(Purpose::Send)) {
            return Err(format!(
                "Location '{}' must select a connection on Party '{}'",
                location.name, party.name
            ));
        }
        return Ok(None);
    };
    let entry = find(party, name)?;
    if entry.address != location.address || location.party.as_ref() != Some(&party.name) {
        return Err(format!(
            "Location '{}' disagrees with its Party connection",
            location.name
        ));
    }
    entry.identity(party, Purpose::Send).map(Some)
}

fn bind(
    parties: &[PartyConfiguration],
    at: &mut ConfiguredLocation,
    receive: bool,
) -> Result<(), String> {
    let invalid = || {
        format!(
            "Location '{}' needs one Party connection with no overrides",
            at.name
        )
    };
    let Some(name) = &at.connection else {
        if at.address.trim().is_empty() {
            return Err(format!(
                "Location '{}' requires an address or connection",
                at.name
            ));
        }
        for party in parties.iter().filter(|p| !p.connections.is_empty()) {
            if (at.party.as_ref() == Some(&party.name)
                && party.connections.iter().any(|e| e.allows(Purpose::Send)))
                || (at.accept.party.contains(&party.name)
                    && party.connections.iter().any(|e| e.allows(Purpose::Receive)))
            {
                return Err(invalid());
            }
        }
        return Ok(());
    };
    let (owner, side) = match (&at.party, at.accept.party.as_slice()) {
        (Some(party), []) => (party, Purpose::Send),
        (None, [party]) if receive => (party, Purpose::Receive),
        _ => return Err(invalid()),
    };
    let party = parties
        .iter()
        .find(|p| p.name == *owner)
        .ok_or_else(invalid)?;
    let entry = find(party, name)?;
    if at.secret.is_some() || (!at.address.is_empty() && at.address != entry.address) {
        return Err(invalid());
    }
    let identity = entry.identity(party, side)?;
    if side == Purpose::Receive {
        let mechanisms = &mut at.accept.mechanism;
        if mechanisms.is_empty() {
            mechanisms.push(identity.mechanism.clone());
        } else if mechanisms.as_slice() != std::slice::from_ref(&identity.mechanism) {
            return Err(invalid());
        }
    }
    at.address.clone_from(&entry.address);
    Ok(())
}

pub(super) fn resolve(doc: &mut XmipConfigurationDocument) -> Result<(), String> {
    for party in &doc.parties {
        validate(party)?;
    }
    for location in &mut doc.receive_locations {
        bind(&doc.parties, location, true)?;
    }
    for location in &mut doc.send_locations {
        bind(&doc.parties, location, false)?;
    }
    for app in &mut doc.applications {
        for bound in &mut app.receive_locations {
            bind(&doc.parties, &mut bound.location, true)?;
        }
        for bound in &mut app.send_ports {
            bind(&doc.parties, &mut bound.location, false)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::parse_toml;

    /// A node's configuration, its names the test cluster's.
    fn source() -> String {
        let cluster = crate::fixture::test_cluster();
        let node = &cluster.node(0).name;
        format!(
            "[service]\nname = \"n\"\ncluster_name = \"{}\"\nnode_name = \"{node}\"\n{}",
            cluster.name,
            BOUND.replace("<node>", node)
        )
    }

    const BOUND: &str = r#"
[[parties]]
name = "Supplier"
identities = [{mechanism = "password", purpose = "both", value = "client", secret = "login"}]
[[parties.connections]]
name = "Orders"
direction = "both"
transport = "https"
address = "https://supplier/orders"
secret = "login"
[[receive_locations]]
name = "In"
connection = "Orders"
accept.party = ["Supplier"]
[[applications]]
name = "Orders"
[[applications.receive_locations]]
node = "<node>"
name = "Poll"
party = "Supplier"
connection = "Orders"
[[send_locations]]
name = "Out"
party = "Supplier"
connection = "Orders"
"#;

    #[test]
    fn one_endpoint_for_listening_polling_and_sending() {
        let doc = parse_toml(&source()).expect("resolves");
        let listener = &doc.receive_locations[0];
        assert_eq!(listener.accept.mechanism, ["password"]);
        let poll = &doc.applications[0].receive_locations[0].location;
        assert_eq!(poll.address, "https://supplier/orders");
        assert_eq!(listener.address, poll.address);
        assert_eq!(doc.send_locations[0].address, poll.address);
        assert_eq!(
            parse_toml(&toml::to_string(&doc).expect("write")).expect("read"),
            doc
        );
    }

    #[test]
    fn a_connection_cannot_be_redirected_or_used_in_the_wrong_direction() {
        let source = source();
        for extra in ["address = 'https://other'", "secret = 'other'"] {
            assert!(parse_toml(&format!("{source}{extra}")).is_err());
        }
        for (key, value) in [
            ("https://supplier", "https://user:password@supplier"),
            (
                "https://supplier/orders",
                "https://supplier/orders?token=value",
            ),
            ("direction = \"both\"", "direction = 'incoming'"),
            ("direction = \"both\"", "direction = 'outgoing'"),
            ("transport = \"https\"", "transport = 'sftp'"),
            ("secret = \"login\"\n", "secret = 'other'\n"),
            ("connection = \"Orders\"", "connection = 'missing'"),
            ("connection = \"Orders\"", "address = 'https://other'"),
        ] {
            assert!(parse_toml(&source.replace(key, value)).is_err(), "{value}");
        }
    }
}
