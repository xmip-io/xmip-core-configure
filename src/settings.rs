//! A Location's settings, as its TOML holds them, and their validation
//! against the declaration its technology makes (ADR-0064, amendment
//! 2026-09-26).
//!
//! ```toml
//! [[receive_locations]]
//! name = "orders"
//! address = "kafka://broker.example:9092"
//! contract = "xmip-core-contract-json-schema"
//!
//! [receive_locations.settings]
//! topic = "orders"
//!
//! [receive_locations.contract_settings]
//! reference = "schemas/order.json"
//! ```
//!
//! What a setting may be is never this crate's: every technology declares
//! its own (`xcore::settings::Settings`), and [`location_problems`] reads a
//! Location's tables through that declaration — the same reading the
//! technology builds itself with — so what start refuses and what the
//! technology is given cannot disagree. Which technologies there are is not
//! this crate's either: the caller hands over the declarations it carries.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use xcore::settings::{Applies, Given, Settings};

use crate::ConfiguredLocation;

/// A settings table as written: a Location's `settings` or
/// `contract_settings`, or a node's `[tuning]`, each read through the
/// declaration of whoever takes it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LocationSettings(pub toml::Table);

// A table can hold a float, and a float is not Eq. No setting is a float —
// the declaration refuses one — so equality here is the documents' equality
// the configuration model has always derived.
impl Eq for LocationSettings {}

impl LocationSettings {
    /// Whether the Location gave nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The table as a technology's declaration reads it: each value as TOML
    /// wrote it, by its key.
    #[must_use]
    pub fn given(&self) -> Vec<(String, Given)> {
        self.0
            .iter()
            .map(|(name, value)| (name.clone(), given(value)))
            .collect()
    }
}

/// A TOML value as a declaration reads it.
fn given(value: &toml::Value) -> Given {
    match value {
        toml::Value::String(text) => Given::Text(text.clone()),
        toml::Value::Integer(number) => Given::Integer(*number),
        toml::Value::Boolean(flag) => Given::Boolean(*flag),
        toml::Value::Float(_) => Given::Other("float"),
        toml::Value::Datetime(_) => Given::Other("date"),
        toml::Value::Array(_) => Given::Other("array"),
        toml::Value::Table(table) => Given::Table(
            table
                .iter()
                .map(|(key, value)| (key.clone(), given(value)))
                .collect(),
        ),
    }
}

/// The declarations a caller carries, each by what a Location names its
/// technology with: a transport by every scheme it declares, a contract by
/// its module name. What the runtime's catalogue holds.
pub type Declarations = BTreeMap<&'static str, &'static Settings>;

pub use net::PATH_SCHEME;

impl ConfiguredLocation {
    /// The scheme its address is entered with, lowercase — `sftp`, `https`
    /// — or [`PATH_SCHEME`] for a path: what chooses the transport that
    /// moves it, as that transport declares its schemes (ADR-0010 and
    /// ADR-0064, amendments 2026-10-28), read by `net::scheme_of`.
    #[must_use]
    pub fn scheme(&self) -> String {
        net::scheme_of(&self.address)
    }

    /// The secret its `secret` names, where it names one: the name read
    /// as a secret's name is (`xcore::SecretName`), or why it is none.
    ///
    /// # Errors
    ///
    /// In words naming the Location, where the name is not one.
    #[must_use]
    pub fn secret_name(&self) -> Option<Result<xcore::SecretName, String>> {
        self.secret.as_ref().map(|name| {
            xcore::SecretName::new(name.clone())
                .map_err(|why| format!("the Location '{}': its secret {why}", self.name))
        })
    }
}

/// What is wrong with `location`'s settings on `side`, one sentence each
/// naming the Location, its technology and the setting: every setting its
/// transport's or contract's declaration refuses, and contract settings
/// given without a contract.
///
/// A technology `declared` does not hold is not judged here: which
/// technologies a node carries is its caller's to say.
#[must_use]
pub fn location_problems(
    location: &ConfiguredLocation,
    side: Applies,
    declared: &Declarations,
) -> Vec<String> {
    let mut problems = Vec::new();
    let name = &location.name;

    if let Some(Err(refused)) = location.secret_name() {
        problems.push(refused);
    }
    problems.extend(location.text_encoding().err());
    if let Some(settings) = declared.get(location.scheme().as_str())
        && let Err(refused) = settings.read(side, &location.settings.given())
    {
        for refusal in refused.0 {
            problems.push(format!("the Location '{name}': {refusal}"));
        }
    }

    match &location.contract {
        Some(contract) => {
            if let Some(settings) = declared.get(contract.as_str())
                && let Err(refused) = settings.read(side, &location.contract_settings.given())
            {
                for refusal in refused.0 {
                    problems.push(format!("the Location '{name}': {refusal}"));
                }
            }
        }
        None if !location.contract_settings.is_empty() => problems.push(format!(
            "the Location '{name}' gives contract_settings and names no contract"
        )),
        None => {}
    }

    // ADR-0019 clause 1 and its mirror: a Receive Location declares what it
    // accepts, a Send Location what it presents. Neither reads the other's.
    if side == Applies::Send && !location.accept.is_empty() {
        problems.push(format!(
            "the Send Location '{name}' gives accept, which only a Receive Location reads"
        ));
    }
    if side == Applies::Send && !location.limits.is_empty() {
        problems.push(format!(
            "the Send Location '{name}' gives limits, which only a Receive Location reads"
        ));
    }
    for problem in location.limits.problems() {
        problems.push(format!("the Location '{name}': {problem}"));
    }

    problems
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::{ReceiveLimits, parse_toml};
    use xcore::settings::{Kind, Presence, Setting};

    const KAFKA: &Settings = &Settings {
        technology: "xmip-core-transport-kafka",
        settings: &[
            Setting {
                name: "topic",
                kind: Kind::Text,
                presence: Presence::Required,
                meaning: "The topic a Location reads or writes.",
                applies: Applies::Both,
            },
            Setting {
                name: "group",
                kind: Kind::Text,
                presence: Presence::Optional,
                meaning: "The consumer group a Receive Location reads in.",
                applies: Applies::Receive,
            },
        ],
    };

    fn declared() -> Declarations {
        BTreeMap::from([("kafka", KAFKA)])
    }

    fn location(settings: &str) -> ConfiguredLocation {
        let source = format!(
            "[service]\nname = \"n\"\ncluster_name = \"c\"\nnode_name = \"d\"\n\
             [[send_locations]]\nname = \"out\"\nstart = true\n\
             address = \"kafka://broker:9092\"\n\
             {settings}"
        );
        parse_toml(&source).expect("parses").send_locations[0].clone()
    }

    #[test]
    fn a_secret_is_named_as_a_secret_name_is_and_said_where_it_is_not() {
        let topic = "[send_locations.settings]\ntopic = \"orders\"\n";
        let named = location(&format!("secret = \"party-x.out\"\n{topic}"));
        let read = named.secret_name().expect("named").expect("a name");
        assert_eq!(read.as_str(), "party-x.out");
        let wrong = location(&format!("secret = \"party x\"\n{topic}"));
        let said = location_problems(&wrong, Applies::Send, &declared());
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("the Location 'out': its secret"),
            "{said:?}"
        );
        assert_matches!(location("").secret_name(), None);
    }

    #[test]
    fn a_location_its_declaration_reads_has_no_problem() {
        let sound = location("[send_locations.settings]\ntopic = \"orders\"\n");
        assert_eq!(sound.settings.given().len(), 1);
        assert_eq!(
            location_problems(&sound, Applies::Send, &declared()),
            [] as [String; 0]
        );
    }

    #[test]
    fn unknown_wrong_kind_missing_and_other_side_each_name_the_setting() {
        let unsound = location("[send_locations.settings]\ncolor = \"lime\"\ngroup = \"g\"\n");
        let problems = location_problems(&unsound, Applies::Send, &declared());
        assert_eq!(problems.len(), 3, "{problems:?}");
        for word in ["color", "group", "topic"] {
            assert!(
                problems
                    .iter()
                    .any(|p| p.contains(word) && p.contains("kafka")),
                "{word}: {problems:?}"
            );
        }
        let wrong = location("[send_locations.settings]\ntopic = 7\n");
        let problems = location_problems(&wrong, Applies::Send, &declared());
        assert!(problems[0].contains("as text"), "{problems:?}");
    }

    #[test]
    fn contract_settings_without_a_contract_are_refused() {
        let unsound = location("[send_locations.contract_settings]\nreference = \"a.json\"\n");
        let problems = location_problems(&unsound, Applies::Send, &Declarations::new());
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("names no contract"));
    }

    #[test]
    fn limits_are_read_on_a_receive_location_and_refused_on_a_send_location() {
        let limited = location("[send_locations.limits]\nmessages_per_second = 0\n");
        let problems = location_problems(&limited, Applies::Send, &Declarations::new());
        assert_eq!(
            problems[0],
            "the Send Location 'out' gives limits, which only a Receive Location reads"
        );
        let problems = location_problems(&limited, Applies::Receive, &Declarations::new());
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains(ReceiveLimits::MESSAGES),
            "{problems:?}"
        );
    }

    #[test]
    fn accept_is_read_on_a_receive_location_and_refused_on_a_send_location() {
        let accepting = location("[send_locations.accept]\nmechanism = [\"circumstance\"]\n");
        assert_eq!(accepting.accept.mechanism, ["circumstance"]);
        let problems = location_problems(&accepting, Applies::Send, &Declarations::new());
        assert_eq!(
            problems,
            ["the Send Location 'out' gives accept, which only a Receive Location reads"]
        );
        assert_eq!(
            location_problems(&accepting, Applies::Receive, &Declarations::new()),
            [] as [String; 0]
        );

        let source = "[service]\nname = \"n\"\ncluster_name = \"c\"\nnode_name = \"d\"\n\
             [[receive_locations]]\nname = \"in\"\nstart = true\n\
             address = \"a\"\n[receive_locations.accept]\nparty = [\"party-x\"]\n";
        let read = parse_toml(source).expect("a Party list is read");
        assert_eq!(read.receive_locations[0].accept.party, ["party-x"]);
        let refused = parse_toml(&source.replace("party =", "parties ="));
        assert_matches!(refused, Err(_), "an unknown key is refused");
    }

    #[test]
    fn a_technology_the_caller_does_not_carry_is_not_judged_here() {
        let unknown = location("[send_locations.settings]\nanything = 1\n");
        assert_eq!(
            location_problems(&unknown, Applies::Send, &Declarations::new()),
            [] as [String; 0]
        );
    }

    #[test]
    fn the_scheme_an_address_is_entered_with_chooses_and_a_path_is_a_files() {
        for (address, scheme) in [
            ("SFTP://party-x@host:22/in", "sftp"),
            ("https://party-x.example/orders", "https"),
            ("ftps://host/out", "ftps"),
            ("file:///var/xmip/in", "file"),
            ("/var/xmip/in", "file"),
            ("C:\\xmip\\in", "file"),
        ] {
            let mut entered = location("");
            entered.address = address.to_string();
            assert_eq!(entered.scheme(), scheme, "{address}");
        }
        let unsound = location("[send_locations.settings]\ncolor = \"lime\"\n");
        let problems = location_problems(&unsound, Applies::Send, &declared());
        assert!(
            problems.iter().any(|p| p.contains("kafka")),
            "by scheme: {problems:?}"
        );
    }

    #[test]
    fn settings_round_trip_through_the_document() {
        let source = "[service]\nname = \"n\"\ncluster_name = \"c\"\nnode_name = \"d\"\n\
             [[receive_locations]]\nname = \"in\"\nstart = true\n\
             address = \"kafka://b:1\"\n\
             contract = \"xmip-core-contract-json-schema\"\n\
             [receive_locations.settings]\ntopic = \"orders\"\n";
        let document = parse_toml(source).expect("parses");
        let written = toml::to_string(&document).expect("writes");
        assert_eq!(parse_toml(&written).expect("reads back"), document);
    }
}
