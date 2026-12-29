//! The Ports of a Xmip Application and the Locations it designs at them,
//! with the runtime's settings the configuration gives each (ADR-0031,
//! amendment 2026-10-01; `runtime-model.md` section 20, *Where the
//! runtime's settings are configured*).
//!
//! ```toml
//! [[xmip_applications.receive_ports]]
//! name = "Invoices"
//! allow_large_message = true        # its Locations may take large Messages
//!
//! [[xmip_applications.receive_locations]]
//! name         = "InvoicesHttp"
//! receive_port = "Invoices"         # a Location without a Port is refused
//! depth        = "light"            # transfer | light | context
//! requires     = ["firewall-party-x"]  # what a node taking it declares
//! allow_large_message = true        # over the node's ceiling, streamed
//!
//! [[xmip_applications.send_ports]]
//! name            = "ErpOut"
//! send_locations  = ["ErpPrimary", "ErpBackup"]       # tried in order
//! retry           = { attempts = 3, backoff = "5s" }  # on the active Location
//! failover        = "next"          # next | none
//! correlation = "PerParty"      # one at a time per key, as the set says
//! allow_large_message = true        # its Send Locations take its switch
//! ```
//!
//! A Receive Location names its Receive Port and states its processing depth
//! (`runtime-model.md` sections 6 and 7); one that does not, or names a Port
//! the Application does not declare, is a problem of the Application,
//! refused at startup phase 3 with the rest of it. Every Receive Location
//! answers its caller: a result code, or a response Message where a Work
//! Process composes one. A Send
//! Port states its policy (section 10). Any of them may name a correlation
//! set (`crate::correlation`): what passes it goes one at a time per key.
//! A Receive Location, Work Process or Send Port may name the Node
//! capabilities a node must declare to take it, [`REQUIRES`]: only a node
//! serving its stage and declaring each of them takes it (`crate::placed`).
//! A word a key does not have is refused as the Application is read.
//!
//! **A Receive Location, a Receive Port and a Send Port say whether they
//! take large Messages**, [`ALLOW_LARGE_MESSAGE`], off where they say
//! nothing (open problem 256; the owner, 2026-12-02: *What if we would have
//! a switch, like Allow Large Message. Such a switch would allow large
//! messages*). A large Message is one over the node's ceiling, `[tuning]
//! whole_chunks`. A Receive Location takes one only where its Receive Port
//! takes them too, and one switched at a Port that is not is a problem of
//! the Application; a Send Port's Send Locations take its switch; a Send
//! Port Group takes them where every Port in it does ([`takes_large`]). The
//! runtime refuses at start a switched one whose steps do not all stream,
//! carries and sends its large Messages in a lane of their own, and routes
//! a large Message only to a destination that takes them.

use serde::{Deserialize, Serialize};

use crate::LocationSettings;
use crate::step::Attached;

/// Which destination and which Receive Location take large Messages, the
/// switch's rules (`large.rs`).
mod large;
pub mod receive;
mod retry;

pub use retry::Retry;

pub use large::{receives_large, takes_large};

/// A Receive Port as designed: its name, what it attaches
/// ([`crate::step`]) and the Correlation it names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesignedReceivePort {
    pub name: String,
    /// Display only. Never selects a credential or restricts admission.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_party: Option<String>,
    /// The Contract at this level, independent of the other receive level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract: Option<String>,
    #[serde(default, skip_serializing_if = "LocationSettings::is_empty")]
    pub contract_settings: LocationSettings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validate: Option<bool>,
    /// The Correlation what passes it goes one at a time per key by
    /// (`crate::correlation`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prepare: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debatch: Option<String>,
    /// Whether its Receive Locations may take large Messages
    /// ([`ALLOW_LARGE_MESSAGE`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_large_message: bool,
}

/// A Work Process as designed: its name, the compiled unit that is its
/// flow, where it names one ([`crate::step`]), and the Correlation it
/// names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesignedWorkProcess {
    pub name: String,
    /// The Correlation its Messages go one at a time per key by
    /// (`crate::correlation`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "LocationSettings::is_empty")]
    pub settings: LocationSettings,
    /// The Node capabilities a node must declare to run it ([`REQUIRES`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
}

/// The key a Receive Location, Work Process or Send Port names the Node
/// capabilities under that a node must declare to take it, beside serving
/// its stage: words naming what a node's environment gives it, a firewall
/// opening or software installed, matched and never read
/// (`node::Capability::node_capabilities`; ADR-0056, amendment 2026-11-24).
/// Never a node's name: which node takes the work is placement's.
pub const REQUIRES: &str = "requires";

/// The key a Receive Location, a Receive Port and a Send Port say under
/// whether they take large Messages, those over the node's ceiling:
/// `true`, or off where it says nothing (open problem 256).
pub const ALLOW_LARGE_MESSAGE: &str = "allow_large_message";

/// What a designed Port's or Location's keys mean, in the words an
/// editor's hover and a designer show beside the key (`xmip-core-operate`'s
/// `design::keys`), as [`crate::ConfiguredLocation::MEANINGS`] says a
/// Location's.
pub const MEANINGS: [(&str, &str); 4] = [
    crate::source_party::MEANING,
    crate::contact::MEANING,
    (
        ALLOW_LARGE_MESSAGE,
        "Whether it takes large Messages, those over the node's ceiling ([tuning] \
         whole_chunks). Off, the default: a Receive Location refuses one before its sender \
         is told, and routing never sends one to this Send Port; one nothing takes is a \
         Dead Message saying why. On: it streams a Message whatever its size, and the node \
         refuses to start it where a step it configures holds a Message whole — a \
         Correlation keyed on the content, a Send Location whose transport gathers. \
         Routing reads nothing of a large Message's content, so a filter on it declines, \
         saying why. Every Message it takes, small ones too, takes the node's large lane \
         ([tuning] large_threads, large_chunks_per_thread), apart from the rest. A Receive \
         Location takes them only where its Receive Port does too; a Send Port's Send \
         Locations take its switch; a Send Port Group takes them where every Port in it \
         does.",
    ),
    (crate::presenting::PARTY, crate::presenting::PORT_PARTY),
];

/// How far Xmip interprets the content (`runtime-model.md` section 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Depth {
    /// No deserialization and no payload inspection.
    Transfer,
    /// Routed on metadata.
    Light,
    /// Interpreted through Content, Contract and Path.
    Context,
}

/// `failover`: where a Send Port goes when its active Send Location has
/// failed its retries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Failover {
    /// The next Send Location, in the order configured.
    Next,
    /// None: the Message fails.
    None,
}

/// `on_failure`: what an ordered sequence does when one of it fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OnFailure {
    /// The sequence waits behind it.
    Block,
    /// It is set aside and the sequence continues.
    Skip,
}

/// A Receive Location as designed: its name, the Receive Port it belongs
/// to, and the depth it states. The binding gives it its transport, address
/// and node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesignedReceiveLocation {
    pub name: String,
    /// Whom to ask about it ([`crate::contact`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<String>,
    /// Display only. Never selects a credential or restricts admission.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_party: Option<String>,
    /// The Contract at this level, independent of the other receive level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract: Option<String>,
    #[serde(default, skip_serializing_if = "LocationSettings::is_empty")]
    pub contract_settings: LocationSettings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validate: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receive_port: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<Depth>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prepare: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debatch: Option<String>,
    /// The Correlation its Streams are spread over; none, and they go
    /// one at a time, keyed by its name (`crate::correlation`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation: Option<String>,
    /// The Node capabilities a node must declare to take it ([`REQUIRES`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
    /// Whether it takes large Messages, where its Receive Port does too
    /// ([`ALLOW_LARGE_MESSAGE`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_large_message: bool,
}

/// A Send Port as designed, with its policy. The binding gives it the Send
/// Location it leaves by.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesignedSendPort {
    pub name: String,
    /// Whom to ask about it ([`crate::contact`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<String>,
    /// Its Send Locations, by name, tried in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub send_locations: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry: Option<Retry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failover: Option<Failover>,
    /// The Correlation its Messages pass it by, one at a time per key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prepare: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debatch: Option<String>,
    /// The Node capabilities a node must declare to take it ([`REQUIRES`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
    /// Whether it takes large Messages, its Send Locations with it
    /// ([`ALLOW_LARGE_MESSAGE`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_large_message: bool,
    /// The Party whose `send` identities the Send Locations it leaves by
    /// present where they name none ([`crate::presenting`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub party: Option<String>,
}

impl DesignedSendPort {
    /// The Send Locations it leaves by, in the order they are tried: those
    /// its `send_locations` names, or, naming none, the one a binding
    /// gives it, named as the Port (ADR-0064). The one rule the runtime
    /// sends by and a Send Location's identity is resolved by.
    #[must_use]
    pub fn leaves_by(&self) -> &[String] {
        if self.send_locations.is_empty() {
            std::slice::from_ref(&self.name)
        } else {
            &self.send_locations
        }
    }
}

/// What a Port or Location as designed attaches.
macro_rules! attaching {
    ($($designed:ty),*) => {$(
        impl $designed {
            /// What it attaches ([`crate::step`]).
            #[must_use]
            pub fn attached(&self) -> Attached<'_> {
                Attached {
                    prepare: &self.prepare,
                    transform: self.transform.as_deref(),
                    promote: self.promote.as_deref(),
                    demote: self.demote.as_deref(),
                    debatch: self.debatch.as_deref(),
                }
            }
        }
    )*};
}

attaching!(
    DesignedReceivePort,
    DesignedReceiveLocation,
    DesignedSendPort
);

/// What is wrong with the Receive Locations of `application` at its
/// `receive_ports`, one sentence each.
pub(crate) fn receive_problems(
    application: &str,
    receive_ports: &[DesignedReceivePort],
    locations: &[DesignedReceiveLocation],
    problems: &mut Vec<String>,
) {
    receive::check(application, receive_ports, locations, problems);
    for location in locations {
        let name = &location.name;
        match &location.receive_port {
            None => problems.push(format!(
                "the Receive Location '{name}' of '{application}' names no receive_port"
            )),
            Some(port) => match receive_ports.iter().find(|declared| &declared.name == port) {
                None => problems.push(format!(
                    "the Receive Location '{name}' of '{application}' names the Receive Port \
                     '{port}', which the Application does not declare"
                )),
                Some(declared) if location.allow_large_message && !declared.allow_large_message => {
                    problems.push(format!(
                        "the Receive Location '{name}' of '{application}' takes large Messages \
                         and its Receive Port '{port}' does not; set {ALLOW_LARGE_MESSAGE} on \
                         both, or on neither"
                    ));
                }
                Some(_) => {}
            },
        }
        if location.depth.is_none() {
            problems.push(format!(
                "the Receive Location '{name}' of '{application}' states no depth \
                 (transfer, light or context)"
            ));
        }
    }
}

/// What is wrong with the policy of each of `application`'s Send Ports.
pub(crate) fn send_problems(
    application: &str,
    ports: &[DesignedSendPort],
    problems: &mut Vec<String>,
) {
    for port in ports {
        let name = &port.name;
        if let Some(retry) = &port.retry {
            if retry.attempts == 0 {
                problems.push(format!(
                    "the Send Port '{name}' of '{application}' retries 0 attempts; leave retry \
                     out to try once"
                ));
            }
            if let Err(error) = xcore::settings::duration(&retry.backoff) {
                problems.push(format!(
                    "the retry backoff of the Send Port '{name}' of '{application}': {error}"
                ));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for location in &port.send_locations {
            if location.trim().is_empty() || !seen.insert(location.as_str()) {
                problems.push(format!(
                    "the Send Port '{name}' of '{application}' names the Send Location \
                     '{location}' empty or twice"
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use crate::parse_application;

    const INVOICES: &str = r#"name = "Invoices"

[[receive_ports]]
name = "Invoices"

[[receive_locations]]
name = "InvoicesHttp"
receive_port = "Invoices"
depth = "light"

[[send_ports]]
name = "ErpOut"
send_locations = ["ErpPrimary", "ErpBackup"]
retry = { attempts = 3, backoff = "5s" }
failover = "next"
correlation = "PerParty"
"#;

    #[test]
    fn the_ports_and_their_settings_read_as_the_record_writes_them() {
        let application = parse_application(INVOICES).expect("reads");
        assert!(
            application.problems().is_empty(),
            "{:?}",
            application.problems()
        );
        let location = &application.receive_locations[0];
        assert_eq!(location.receive_port.as_deref(), Some("Invoices"));
        assert_eq!(location.depth, Some(super::Depth::Light));
        let port = &application.send_ports[0];
        assert_eq!(port.send_locations, ["ErpPrimary", "ErpBackup"]);
        assert_eq!(port.retry.as_ref().map(|r| r.attempts), Some(3));
        assert_eq!(port.failover, Some(super::Failover::Next));
        assert_eq!(port.correlation.as_deref(), Some("PerParty"));
    }

    #[test]
    fn a_location_without_its_port_or_its_statements_is_refused() {
        let problems = parse_application(
            &INVOICES
                .replace("receive_port = \"Invoices\"\n", "")
                .replace("depth = \"light\"\n", ""),
        )
        .expect("reads")
        .problems();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(
            problems[0].contains("names no receive_port"),
            "{problems:?}"
        );
        assert!(problems[1].contains("states no depth"), "{problems:?}");

        let elsewhere = parse_application(
            &INVOICES.replace("receive_port = \"Invoices\"", "receive_port = \"Orders\""),
        )
        .expect("reads")
        .problems();
        assert!(elsewhere[0].contains("'Orders'"), "{elsewhere:?}");
    }

    #[test]
    fn a_bad_backoff_is_refused() {
        let problems = parse_application(&INVOICES.replace("\"5s\"", "\"soon\""))
            .expect("reads")
            .problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("backoff"), "{problems:?}");
    }

    #[test]
    fn a_word_a_key_does_not_have_is_refused_as_it_reads() {
        for (from, to) in [
            ("\"light\"", "\"deep\""),
            ("\"next\"", "\"random\""),
            ("correlation", "order_key"),
        ] {
            assert_matches!(
                parse_application(&INVOICES.replace(from, to)),
                Err(_),
                "{to}"
            );
        }
    }

    /// `INVOICES` with `allow_large_message = true` on the Receive Port,
    /// the Receive Location and the Send Port where each says so.
    fn switched(port: bool, location: bool, send: bool) -> String {
        let on = |at: bool, after: &str| {
            if at {
                format!("{after}\nallow_large_message = true")
            } else {
                after.to_string()
            }
        };
        INVOICES
            .replace(
                "[[receive_ports]]\nname = \"Invoices\"",
                &on(port, "[[receive_ports]]\nname = \"Invoices\""),
            )
            .replace("depth = \"light\"", &on(location, "depth = \"light\""))
            .replace(
                "correlation = \"PerParty\"",
                &on(send, "correlation = \"PerParty\""),
            )
    }

    #[test]
    fn the_switch_is_off_where_it_says_nothing_and_reads_on_each_of_the_three() {
        let off = parse_application(INVOICES).expect("reads");
        assert!(!off.receive_ports[0].allow_large_message);
        assert!(!off.receive_locations[0].allow_large_message);
        assert!(!off.send_ports[0].allow_large_message);
        let written = toml::to_string(&off.send_ports[0]).expect("writes");
        assert!(!written.contains(super::ALLOW_LARGE_MESSAGE), "{written}");

        let on = parse_application(&switched(true, true, true)).expect("reads");
        assert!(on.problems().is_empty(), "{:?}", on.problems());
        assert!(on.receive_ports[0].allow_large_message);
        assert!(on.receive_locations[0].allow_large_message);
        assert!(on.send_ports[0].allow_large_message);
        // A Receive Port may take them while a Location at it does not.
        let port_only = parse_application(&switched(true, false, false)).expect("reads");
        assert!(
            port_only.problems().is_empty(),
            "{:?}",
            port_only.problems()
        );
    }

    #[test]
    fn a_location_taking_large_messages_at_a_port_that_does_not_is_refused() {
        let problems = parse_application(&switched(false, true, false))
            .expect("reads")
            .problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("takes large Messages and its Receive Port 'Invoices' does not"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_send_port_or_a_group_of_switched_ports_takes_large_messages_a_work_process_never() {
        use route::Subscriber;

        let application = parse_application(&format!(
            "{}\n[[send_ports]]\nname = \"Archive\"\nallow_large_message = true\n\n\
             [[send_ports]]\nname = \"Small\"\n\n\
             [[send_port_groups]]\nname = \"Large\"\nsend_ports = [\"ErpOut\", \"Archive\"]\n\n\
             [[send_port_groups]]\nname = \"Mixed\"\nsend_ports = [\"Archive\", \"Small\"]\n\n\
             [[send_port_groups]]\nname = \"Empty\"\n",
            switched(false, false, true)
        ))
        .expect("reads");
        let takes = |to: Subscriber| {
            super::takes_large(&to, &application.send_ports, &application.send_port_groups)
        };
        assert!(takes(Subscriber::SendPort("ErpOut".to_string())));
        assert!(!takes(Subscriber::SendPort("Small".to_string())));
        assert!(!takes(Subscriber::SendPort("Undeclared".to_string())));
        assert!(takes(Subscriber::SendGroup("Large".to_string())));
        assert!(!takes(Subscriber::SendGroup("Mixed".to_string())));
        assert!(!takes(Subscriber::SendGroup("Empty".to_string())));
        assert!(!takes(Subscriber::WorkProcess("Approval".to_string())));
    }
}
