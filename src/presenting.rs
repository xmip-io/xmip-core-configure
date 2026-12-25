//! Whose identities a Send Location presents, and the level they are found
//! at (ADR-0019 clause 3, amendment 2026-12-03; ADR-0006): its own `secret`
//! or the Party its `party` names, then the Party its Send Port names, then
//! the one its Send Port Group names, then the Xmip Sending Process, which
//! presents Xmip's own certificate. The first holder found is presented,
//! every `send` identity it holds that the Location's technology presents,
//! each with its own secret, read as each connection is made.
//!
//! ```toml
//! [[parties]]
//! id = "<a UUIDv7>"
//! name = "party-x"
//! identities = [
//!   { mechanism = "ssh-key", purpose = "send", value = "xmip", secret = "party-x.sftp" },
//!   { mechanism = "mutual-tls", purpose = "send", value = "CN=xmip", secret = "party-x.tls" },
//! ]
//!
//! [[send_locations]]
//! name = "PartyXOut"
//! address = "sftp://sftp.party-x.example/in"
//! party = "party-x"        # or its own secret = "<name>", never both
//!
//! [[xmip_applications.send_ports]]
//! name = "Billing"
//! party = "party-x"        # where the Send Locations it leaves by name none
//!
//! [[xmip_applications.send_port_groups]]
//! name = "Everyone"
//! send_ports = ["Billing"]
//! party = "party-x"        # where its Send Ports and their Locations name none
//! ```
//!
//! One Send Location presents one holder, whichever Port a Message reached
//! it through: the Send Ports that leave by it agree on the Party they name,
//! or none of them names one, and so do the Send Port Groups those Ports are
//! in, where the level decides — otherwise the node is refused in words,
//! saying to name the Party on the Send Location. [`presents`] is the one
//! reading, which the runtime resolves each Send Location by as its node
//! starts and every surface shows; what a technology presents of the
//! holder is the runtime's to decide, by the mechanisms it declares.
//!
//! The Party a level names is also the Party the Send Location delivers
//! to, whoever presents: [`delivers_to`] reads it the same way, past a
//! Location's own secret, and a node draws that Party by its name on the
//! map (ADR-0052, amendment 2026-12-09).

use std::fmt;

use send::{SendChain, SendLevel};
use xcore::Purpose;

use crate::binding::Bound;
use crate::party::PartyConfiguration;
use crate::{
    ConfiguredLocation, DesignedSendPort, SendPortGroup, XmipApplication, XmipConfigurationDocument,
};

/// The key a Send Location, a Send Port and a Send Port Group name the
/// Party under whose `send` identities they present.
pub const PARTY: &str = "party";

/// The name Xmip's own certificate is read under, the one the Xmip Sending
/// Process presents: the node's `[operate]` certificate, never a secret of
/// the Administration Database.
pub const OWN: &str = "operate.certificate";

/// What a Location's `party` means, as an editor's hover shows it.
pub const LOCATION_PARTY: &str = "The Party whose send identities this Send Location presents \
     to the party it connects to, by its name in [[parties]]: each identity the Party \
     holds for send under a mechanism the Location's technology presents, its secret read \
     as each connection is made. A Send Location names its own secret or a Party, never \
     both; naming neither, it presents what its Send Port names, then its Send Port Group, \
     then Xmip's own certificate (ADR-0019 clause 3). A polling Receive Location may name \
     a Party for its outgoing connection. Incoming callers are checked against accept.party.";

/// What a Send Port's or Send Port Group's `party` means.
pub const PORT_PARTY: &str = "The Party it delivers to, by its name in [[parties]], which \
     the map and every from and to name it by; and the Party whose send identities the \
     Send Locations reached through it present, where they name none themselves: a Send \
     Location's own secret or Party first, then its Send Port's, then its Send Port \
     Group's, then Xmip's own certificate (ADR-0019 clause 3). Every Send Port or Group \
     reaching one Send Location names the same Party, or none does.";

/// What a level names to present.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Holder {
    /// The Location's own secret, by its name.
    Own(String),
    /// The Party of this name.
    Party(String),
    /// Xmip's own certificate: the Xmip Sending Process's.
    Xmip,
}

impl Holder {
    /// Its word, as a record and a surface's data carry it: `own`, `party`
    /// or `xmip`.
    #[must_use]
    pub const fn word(&self) -> &'static str {
        match self {
            Self::Own(_) => "own",
            Self::Party(_) => "party",
            Self::Xmip => "xmip",
        }
    }

    /// The secret's or the Party's name; empty for Xmip's own.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Own(name) | Self::Party(name) => name,
            Self::Xmip => "",
        }
    }
}

impl fmt::Display for Holder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Own(secret) => write!(f, "its own secret '{secret}'"),
            Self::Party(party) => write!(f, "the Party '{party}'"),
            Self::Xmip => f.write_str("Xmip's own certificate"),
        }
    }
}

/// Whose identities a Send Location presents, and where that was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presents {
    pub holder: Holder,
    pub level: SendLevel,
    /// The Send Location, Send Port or Send Port Group naming it; empty at
    /// the Xmip Sending Process.
    pub at: String,
}

impl fmt::Display for Presents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.at.is_empty() {
            write!(f, "{}, from the {}", self.holder, self.level.title())
        } else {
            write!(
                f,
                "{}, named on the {} '{}'",
                self.holder,
                self.level.title(),
                self.at
            )
        }
    }
}

/// What one level names: a holder at an artifact, or why its artifacts
/// disagree.
type Named = Result<(Holder, String), String>;

/// Whose identities the Send Location `location` presents, among the Send
/// Ports `ports` and the Send Port Groups `groups`: the first level naming
/// a holder, the Xmip Sending Process naming Xmip's own where nothing below
/// it names one.
///
/// # Errors
/// Where the deciding level disagrees with itself, in words: the Location
/// names both its own secret and a Party, or the Send Ports leaving by it,
/// or the Groups they are in, name different Parties, or one and none.
pub fn presents(
    location: &ConfiguredLocation,
    ports: &[DesignedSendPort],
    groups: &[SendPortGroup],
) -> Result<Presents, String> {
    let name = location.name.as_str();
    let own = match (&location.secret, &location.party) {
        (Some(secret), Some(party)) => Some(Err(format!(
            "the Send Location '{name}' names its own secret '{secret}' and the Party \
             '{party}'; it presents one of them, so name one"
        ))),
        (Some(secret), None) => Some(Ok((Holder::Own(secret.clone()), name.to_string()))),
        (None, Some(party)) => Some(Ok((Holder::Party(party.clone()), name.to_string()))),
        (None, None) => None,
    };
    let (port, group) = above(name, ports, groups);
    let chain = SendChain {
        location: own,
        port,
        group,
        process: Some(Ok((Holder::Xmip, String::new()))),
    };
    let Some((named, level)) = chain.resolve() else {
        return Err(format!("the Send Location '{name}' resolves no holder"));
    };
    let (holder, at) = named?;
    Ok(Presents { holder, level, at })
}

/// The Party the Send Location `location` delivers to, among the Send Ports
/// `ports` and the Send Port Groups `groups`: the one it names itself,
/// `named`, else the one the Send Ports leaving by it agree on, else the
/// one their Groups agree on — whoever presents, its own secret included.
/// None where no level names one, or the first that does disagrees with
/// itself. What a node draws the Party it delivers to by (ADR-0052,
/// amendment 2026-12-09).
#[must_use]
pub fn delivers_to(
    (location, named): (&str, Option<&str>),
    ports: &[DesignedSendPort],
    groups: &[SendPortGroup],
) -> Option<String> {
    if let Some(party) = named {
        return Some(party.to_string());
    }
    let (port, group) = above(location, ports, groups);
    match port.or(group)? {
        Ok((Holder::Party(party), _)) => Some(party),
        _ => None,
    }
}

/// Each Send Port of `applications` by its name and the Party it delivers
/// to, where it or its Group names one: the Party of the first of its Send
/// Locations [`delivers_to`] finds one for, as the Applications are
/// designed, before a binding names any Location's own.
#[must_use]
pub fn ports_delivering(applications: &[XmipApplication]) -> Vec<(String, String)> {
    let mut delivering = Vec::new();
    for application in applications {
        let (ports, groups) = (&application.send_ports, &application.send_port_groups);
        for port in ports {
            let party = port
                .leaves_by()
                .iter()
                .find_map(|location| delivers_to((location.as_str(), None), ports, groups));
            if let Some(party) = party {
                delivering.push((port.name.clone(), party));
            }
        }
    }
    delivering
}

/// What the Send Ports leaving by the Send Location `name` agree to name,
/// and what the Send Port Groups they are in agree to name.
fn above(
    name: &str,
    ports: &[DesignedSendPort],
    groups: &[SendPortGroup],
) -> (Option<Named>, Option<Named>) {
    let reaching: Vec<&DesignedSendPort> = ports
        .iter()
        .filter(|port| port.leaves_by().iter().any(|by| by == name))
        .collect();
    let by_port: Vec<Level<'_>> = reaching
        .iter()
        .map(|port| (port.name.as_str(), port.party.as_deref()))
        .collect();
    let mut by_group = Vec::new();
    for port in &reaching {
        let mut grouped = groups
            .iter()
            .filter(|group| group.send_ports.contains(&port.name))
            .peekable();
        if grouped.peek().is_none() {
            by_group.push(("", None));
        }
        by_group.extend(grouped.map(|group| (group.name.as_str(), group.party.as_deref())));
    }
    (
        agreed("Send Port", name, &by_port),
        agreed("Send Port Group", name, &by_group),
    )
}

/// One artifact of a level, by its name — empty for a Send Port in no
/// Group — and the Party it names.
type Level<'a> = (&'a str, Option<&'a str>);

/// What the artifacts of one level agree on: none where none names a
/// Party, the one Party where every one names it, and why not where they
/// differ.
fn agreed(what: &str, location: &str, named: &[Level<'_>]) -> Option<Named> {
    let (at, party) = named
        .iter()
        .find_map(|(at, party)| party.map(|party| (*at, party)))?;
    if named.iter().all(|(_, other)| *other == Some(party)) {
        return Some(Ok((Holder::Party(party.to_string()), at.to_string())));
    }
    let said: Vec<String> = named
        .iter()
        .map(|(at, party)| {
            let party = party.map_or_else(|| "none".to_string(), |party| format!("'{party}'"));
            if at.is_empty() {
                format!("a Send Port in no {what} names {party}")
            } else {
                format!("'{at}' names {party}")
            }
        })
        .collect();
    Some(Err(format!(
        "the Send Location '{location}' is reached through {what}s that do not name one Party \
         ({}): it presents one, so name the Party on the Send Location",
        said.join(", ")
    )))
}

/// What is wrong with what `document`'s Locations, and the Send Ports and
/// Groups `bound` holds, name to present, one sentence each: a Receive
/// Location with ambiguous credentials, a Send Location that cannot say whose it
/// presents ([`presents`]), and a Party named that `[[parties]]` does not
/// declare or that holds no `send` identity.
#[must_use]
pub fn problems(document: &XmipConfigurationDocument, bound: &Bound) -> Vec<String> {
    let mut problems = Vec::new();
    let bound_receives = document.applications.iter().flat_map(|binding| {
        binding
            .receive_locations
            .iter()
            .map(|bound| &bound.location)
    });
    for location in document.receive_locations.iter().chain(bound_receives) {
        if let Some(party) = &location.party {
            if location.secret.is_some() {
                problems.push(format!(
                    "the Receive Location '{}' names both a secret and a Party",
                    location.name
                ));
            }
            if let Some(why) = sending(&document.parties, party) {
                problems.push(format!(
                    "the Receive Location '{}' names the Party '{party}' to present, {why}",
                    location.name
                ));
            }
        }
    }
    let parties = &document.parties;
    let mut named = |party: &str, at: String| {
        if let Some(why) = sending(parties, party) {
            problems.push(format!("{at} names the Party '{party}', {why}"));
        }
    };
    for location in document.send_locations.iter().chain(&bound.send_locations) {
        if let Some(party) = &location.party {
            named(party, format!("the Send Location '{}'", location.name));
        }
    }
    for port in &bound.designed_send_ports {
        if let Some(party) = &port.party {
            named(party, format!("the Send Port '{}'", port.name));
        }
    }
    for group in &bound.send_port_groups {
        if let Some(party) = &group.party {
            named(party, format!("the Send Port Group '{}'", group.name));
        }
    }
    for location in document.send_locations.iter().chain(&bound.send_locations) {
        if let Err(why) = presents(
            location,
            &bound.designed_send_ports,
            &bound.send_port_groups,
        ) {
            problems.push(why);
        }
    }
    problems
}

/// Why `party`, among `parties`, presents nothing on a send, completing a
/// sentence: none where it is declared and holds a `send` identity. What
/// the Dependency Report's walk finds a Party by too (`crate::dependency`).
pub(crate) fn sending(parties: &[PartyConfiguration], party: &str) -> Option<&'static str> {
    match parties.iter().find(|declared| declared.name == party) {
        None => Some("which [[parties]] does not declare"),
        Some(declared) => declared
            .configured_for(Purpose::Send)
            .next()
            .is_none()
            .then_some("which holds no identity for send"),
    }
}

#[cfg(test)]
mod tests;
