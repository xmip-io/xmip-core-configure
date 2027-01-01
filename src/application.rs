//! The Xmip Application (ADR-0064): an integration as a developer designs
//! it, drawn once and bound by every node that runs it. It is a section of
//! the cluster's one `cluster.xmip`, `[[xmip_applications]]` ([`crate::section`];
//! ADR-0064 and ADR-0031, amendments 2026-10-03), and [`parse_application`]
//! is its one reading.
//!
//! It holds the design and nothing of an environment: its Receive Ports and
//! the Receive Locations at them, its Work Processes and Send Ports by name
//! with the settings the runtime takes from each ([`crate::port`]), the Send
//! Port Groups that gather Send Ports, and its Subscriptions — each
//! `route`'s own [`Subscription`], a filter — one line of Xmip's expression
//! language, compiled as the Application is read (ADR-0066) — and the
//! destination it routes to. Addresses, secrets and which node takes
//! what are the node's, in its binding ([`crate::binding`]). The Node
//! capabilities a node must declare to take a piece of work are the
//! design's, its `requires` ([`crate::port::REQUIRES`]), and never a node's
//! name; a Subscription filters on what a Message holds, never on a node
//! (ADR-0056, amendment 2026-11-24).
//!
//! ```toml
//! [[xmip_applications]]
//! name = "Orders"
//!
//! [[xmip_applications.receive_ports]]
//! name = "Orders"
//!
//! [[xmip_applications.receive_locations]]
//! name = "OrdersIn"
//! receive_port = "Orders"
//! depth = "light"
//!
//! [[xmip_applications.send_ports]]
//! name = "Billing"
//!
//! [[xmip_applications.subscriptions]]
//! id = "billing"
//! destination = { send-port = "Billing" }
//! filter = 'message.MessageType == "Order" && !(message.Amount > 1000)'
//! ```

use std::collections::BTreeSet;

use route::{Subscriber, Subscription};
use serde::{Deserialize, Serialize};

use crate::StepEntry;
use crate::port::{
    self, DesignedReceiveLocation, DesignedReceivePort, DesignedSendPort, DesignedWorkProcess,
};

/// One Xmip Application, as its section of the cluster's TOML says it
/// (ADR-0031). A key the section does not define is refused, so a
/// misspelled list is a problem the developer sees rather than a design
/// that silently lost a part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct XmipApplication {
    /// What the Application is called, the developer's name; what a binding
    /// names it by.
    pub name: String,
    /// Optional containment in the integration browser, independent of routing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_integration: Option<String>,
    /// Other integrations required by this design, independent of placement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
    /// The Receive Ports its Receive Locations belong to: each keeps
    /// Message creation and Publication (`runtime-model.md` section 6).
    #[serde(default)]
    pub receive_ports: Vec<DesignedReceivePort>,
    /// Where Messages enter, each at its Receive Port; the node's binding
    /// gives each its transport, address and node.
    #[serde(default)]
    pub receive_locations: Vec<DesignedReceiveLocation>,
    /// The Work Processes a Subscription may route to, each naming the
    /// compiled unit that is its flow where it names one ([`crate::step`]).
    #[serde(default)]
    pub work_processes: Vec<DesignedWorkProcess>,
    /// Where Messages leave, each with its policy; the binding gives each
    /// its Location.
    #[serde(default)]
    pub send_ports: Vec<DesignedSendPort>,
    /// Send Ports a Subscription reaches together.
    #[serde(default)]
    pub send_port_groups: Vec<SendPortGroup>,
    /// What each published Message is offered to, and where a match goes.
    #[serde(default)]
    pub subscriptions: Vec<Subscription>,
    /// The calls to compiled units its Ports and Locations attach by name
    /// ([`crate::step`], ADR-0066 amendment 2026-10-22).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preparation_steps: Vec<StepEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub promotions: Vec<StepEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub demotions: Vec<StepEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transformations: Vec<StepEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub debatches: Vec<StepEntry>,
}

/// Send Ports a Subscription reaches together: a Send Port Group.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SendPortGroup {
    pub name: String,
    #[serde(default)]
    pub send_ports: Vec<String>,
    /// The Correlation the Group's deliveries go one at a time per key
    /// by: a delivery holds its key until every member Send Port has
    /// succeeded or failed (`crate::correlation`; the owner, 2026-10-27).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation: Option<String>,
    /// The Party whose `send` identities the Send Locations of its Send
    /// Ports present where they and their Port name none
    /// ([`crate::presenting`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub party: Option<String>,
    /// The encoding text leaves in where the Send Location and the
    /// Send Port name none
    /// ([`crate::encoding`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
}

impl XmipApplication {
    /// Whether this Application declares what `destination` names.
    #[must_use]
    pub fn declares(&self, destination: &Subscriber) -> bool {
        let name = destination.name();
        match destination {
            Subscriber::WorkProcess(_) => self.work_processes.iter().any(|p| p.name == name),
            Subscriber::SendPort(_) => self.declares_send_port(name),
            Subscriber::SendGroup(_) => self.send_port_groups.iter().any(|g| g.name == name),
        }
    }

    /// Whether `destination` takes large Messages, as this design's Send
    /// Ports and Send Port Groups say ([`port::takes_large`]).
    #[must_use]
    pub fn takes_large(&self, destination: &Subscriber) -> bool {
        port::takes_large(destination, &self.send_ports, &self.send_port_groups)
    }

    /// Whether its Receive Location `location` takes large Messages, as
    /// its Receive Port says too ([`port::receives_large`]).
    #[must_use]
    pub fn receives_large(&self, location: &str) -> bool {
        self.receive_locations
            .iter()
            .find(|design| design.name == location)
            .is_some_and(|design| {
                let at = design.receive_port.as_deref();
                let port = self
                    .receive_ports
                    .iter()
                    .find(|port| Some(port.name.as_str()) == at);
                port::receives_large(port.is_some_and(|port| port.allow_large_message), design)
            })
    }

    fn declares_send_port(&self, name: &str) -> bool {
        self.send_ports.iter().any(|port| port.name == name)
    }

    /// Everything that makes this design unusable, one sentence each; empty
    /// when it is sound.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let application = &self.name;

        if application.trim().is_empty() {
            problems.push("a Xmip Application requires a name".to_string());
        }

        let ports = self.receive_ports.iter().map(|p| p.name.as_str());
        once_each(application, "Receive Port", ports, &mut problems);
        let locations = self.receive_locations.iter().map(|l| l.name.as_str());
        once_each(application, "Receive Location", locations, &mut problems);
        let processes = self.work_processes.iter().map(|p| p.name.as_str());
        once_each(application, "Work Process", processes, &mut problems);
        let sends = self.send_ports.iter().map(|p| p.name.as_str());
        once_each(application, "Send Port", sends, &mut problems);
        let groups = self.send_port_groups.iter().map(|g| g.name.as_str());
        once_each(application, "Send Port Group", groups, &mut problems);
        let subscriptions = self.subscriptions.iter().map(|s| s.id.as_str());
        once_each(application, "Subscription", subscriptions, &mut problems);

        port::receive_problems(
            application,
            &self.receive_ports,
            &self.receive_locations,
            &mut problems,
        );
        port::send_problems(application, &self.send_ports, &mut problems);

        let requiring = self
            .receive_locations
            .iter()
            .map(|one| ("Receive Location", &one.name, &one.requires))
            .chain(
                self.subscriptions
                    .iter()
                    .map(|one| ("Subscription", &one.id, &one.requires)),
            )
            .chain(
                self.work_processes
                    .iter()
                    .map(|one| ("Work Process", &one.name, &one.requires)),
            )
            .chain(
                self.send_ports
                    .iter()
                    .map(|one| ("Send Port", &one.name, &one.requires)),
            );
        for (what, name, requires) in requiring {
            if let Err(refused) = node::Capability::node_capabilities(requires) {
                problems.push(format!(
                    "the {what} '{name}' of '{application}' {}: {refused}",
                    port::REQUIRES
                ));
            }
        }

        for group in &self.send_port_groups {
            for member in &group.send_ports {
                if !self.declares_send_port(member) {
                    problems.push(format!(
                        "Send Port Group '{}' holds the Send Port '{member}', which the \
                         Application does not declare",
                        group.name
                    ));
                }
            }
        }

        for subscription in &self.subscriptions {
            if !self.declares(&subscription.destination) {
                problems.push(format!(
                    "Subscription '{}' routes to {}, which the Application does not declare",
                    subscription.id,
                    destination_words(&subscription.destination)
                ));
            }
        }

        problems
    }
}

/// Read a Xmip Application from its section's text: `name` and its lists
/// ([`crate::ApplicationSection::text`]). The error is the TOML reader's
/// own words, line and column included.
///
/// # Errors
/// When the text is not TOML, lacks what the Application requires or holds
/// a key it does not define.
pub fn parse_application(source: &str) -> Result<XmipApplication, String> {
    toml::from_str(source).map_err(|error| error.to_string())
}

/// How a problem names a destination: `the Send Port 'Billing'`.
#[must_use]
pub fn destination_words(destination: &Subscriber) -> String {
    let what = match destination {
        Subscriber::WorkProcess(_) => "Work Process",
        Subscriber::SendPort(_) => "Send Port",
        Subscriber::SendGroup(_) => "Send Port Group",
    };
    format!("the {what} '{}'", destination.name())
}

/// Each name present, and present once.
fn once_each<'a>(
    application: &str,
    what: &str,
    names: impl IntoIterator<Item = &'a str>,
    problems: &mut Vec<String>,
) {
    let mut seen = BTreeSet::new();
    for name in names {
        if name.trim().is_empty() {
            problems.push(format!("a {what} of '{application}' requires a name"));
        } else if !seen.insert(name) {
            problems.push(format!(
                "'{application}' declares the {what} '{name}' twice"
            ));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The example `doc/application.md` opens with, as its section's text.
    pub(crate) const ORDERS: &str = r#"name = "Orders"

[[receive_ports]]
name = "Orders"

[[receive_locations]]
name = "OrdersIn"
receive_port = "Orders"
depth = "light"

[[work_processes]]
name = "Approval"

[[send_ports]]
name = "Billing"

[[send_ports]]
name = "Ledger"

[[send_port_groups]]
name = "Books"
send_ports = ["Billing", "Ledger"]

[[subscriptions]]
id = "billing"
destination = { send-port = "Billing" }
filter = 'message.MessageType == "Order" && !(message.Amount > 1000)'

[[subscriptions]]
id = "approval"
destination = { work-process = "Approval" }
filter = 'message.MessageType == "Order" && message.Amount > 1000'
"#;

    fn problems(source: &str) -> Vec<String> {
        parse_application(source).expect("reads").problems()
    }

    #[test]
    fn an_application_parses_with_its_subscriptions_as_route_reads_them() {
        let document = parse_application(ORDERS).expect("parses");

        assert_eq!(document.name, "Orders");
        assert_eq!(document.receive_locations[0].name, "OrdersIn");
        assert_eq!(document.subscriptions.len(), 2);
        assert_eq!(
            document.subscriptions[0].destination,
            Subscriber::SendPort("Billing".to_string())
        );
        assert_eq!(
            document.subscriptions[1].filter.text(),
            "message.MessageType == \"Order\" && message.Amount > 1000"
        );
        assert_eq!(
            document.subscriptions[1]
                .filter
                .names()
                .iter()
                .map(|name| name.text())
                .collect::<Vec<_>>(),
            ["message.Amount", "message.MessageType"]
        );
        assert!(document.problems().is_empty(), "{:?}", document.problems());
    }

    #[test]
    fn a_subscription_routing_to_a_missing_target_is_refused() {
        let source = ORDERS.replace(
            "{ work-process = \"Approval\" }",
            "{ send-port = \"Audit\" }",
        );

        assert_eq!(
            problems(&source),
            [
                "Subscription 'approval' routes to the Send Port 'Audit', which the Application \
              does not declare"
            ]
        );
    }

    #[test]
    fn a_group_member_that_is_not_declared_and_a_name_twice_are_refused() {
        let source = ORDERS
            .replace("[\"Billing\", \"Ledger\"]", "[\"Billing\", \"Archive\"]")
            .replace("name = \"Ledger\"", "name = \"Billing\"");
        let problems = problems(&source);

        assert!(
            problems.contains(&"'Orders' declares the Send Port 'Billing' twice".to_string()),
            "{problems:?}"
        );
        assert!(
            problems.iter().any(|problem| problem.contains("'Archive'")),
            "{problems:?}"
        );
    }

    #[test]
    fn a_filter_that_does_not_compile_refuses_the_application_as_it_loads() {
        for (broken, said) in [
            ("message.Amount > \"x\" + 1", "arithmetic"),
            ("message.Amount = 1000", "is written =="),
            ("Amount > 1000", "message.Amount"),
        ] {
            let source = ORDERS.replace("message.Amount > 1000'", &format!("{broken}'"));
            let refused = parse_application(&source).expect_err("refused");

            assert!(refused.contains(said), "{refused}");
        }
    }

    #[test]
    fn what_a_piece_of_work_requires_reads_and_a_word_that_is_none_is_a_problem() {
        let source = ORDERS
            .replace(
                "depth = \"light\"\n",
                "depth = \"light\"\nrequires = [\"firewall-party-x\"]\n",
            )
            .replace(
                "name = \"Approval\"\n",
                "name = \"Approval\"\nrequires = [\"approval-module\"]\n",
            )
            .replace(
                "name = \"Ledger\"\n",
                "name = \"Ledger\"\nrequires = [\"Ledger\"]\n",
            );
        let application = parse_application(&source).expect("reads");
        assert_eq!(
            application.receive_locations[0].requires,
            ["firewall-party-x"]
        );
        assert_eq!(application.work_processes[0].requires, ["approval-module"]);
        assert_eq!(
            application.problems(),
            [
                "the Send Port 'Ledger' of 'Orders' requires: REFUSED: 'Ledger' is no Node \
                 capability: a Node capability is a word of lowercase letters, digits and \
                 hyphens, opening and closing with a letter or a digit"
            ]
        );
    }

    #[test]
    fn a_misspelled_list_is_refused_not_ignored() {
        let source = ORDERS.replace("[[send_ports]]", "[[send_port]]");
        let refused = parse_application(&source).expect_err("refused");

        assert!(refused.contains("send_port"), "{refused}");
    }
}
