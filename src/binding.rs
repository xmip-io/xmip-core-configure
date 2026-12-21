//! A node's binding of a Xmip Application (ADR-0064): that the node runs
//! it, and the environment's side of what it declares.
//!
//! The Application holds the design, drawn once as a section of the
//! cluster's `cluster.xmip`, `[[xmip_applications]]` ([`crate::section`]);
//! each node's configuration names the Applications it runs in
//! `[[applications]]`, each binding the section of its name, and gives every
//! Receive Location and Send Port it binds an address, the secret it names
//! and the node that takes it, and every Work Process the nodes that run it
//! ([`BoundWorkProcess`]), as the bindings of the platforms Xmip replaces
//! do. The same route is never written again per node.
//!
//! ```toml
//! [[applications]]
//! name = "Orders"
//!
//! [[applications.receive_locations]]
//! name = "OrdersIn"
//! node = "<node>"
//! start = true
//! address = "/var/xmip/in/orders"
//! ```
//!
//! [`binding_problems`] checks what a binding says on its own, its
//! section's design with it; [`bind`] joins it to the Applications it names
//! and takes what one node runs.

use std::collections::BTreeSet;

use route::Subscription;
use serde::{Deserialize, Serialize};

use crate::application::{SendPortGroup, XmipApplication};
use crate::port::{DesignedReceiveLocation, DesignedSendPort};
use crate::section::ApplicationSection;
use crate::{ConfiguredLocation, WorkProcessConfiguration, XmipConfigurationDocument};

mod bound_nodes;
mod bound_receive_port;
mod bound_work_process;

pub use bound_nodes::bound_nodes;
pub use bound_receive_port::BoundReceivePort;
pub use bound_work_process::BoundWorkProcess;

/// `[[applications]]`: one Xmip Application this node runs, the section of
/// its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationBinding {
    /// The Application's name, its section's `name`.
    pub name: String,
    /// The Receive Locations it declares that this environment runs.
    #[serde(default)]
    pub receive_locations: Vec<BoundLocation>,
    /// The Send Ports it declares, each given the Send Location it leaves by.
    #[serde(default)]
    pub send_ports: Vec<BoundLocation>,
    /// The Work Processes it declares that this environment runs, each
    /// bound once for every node that runs it.
    #[serde(default)]
    pub work_processes: Vec<BoundWorkProcess>,
}

/// A Receive Location or a Send Port an Application declares, given its
/// environment: the node that takes it, and the Location's address, start
/// and the secret it names, in the node's own shape. A key neither reads is
/// refused, never ignored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundLocation {
    /// The node that takes it, a `service.node_name`.
    pub node: String,
    #[serde(flatten)]
    pub location: ConfiguredLocation,
}

/// What one node runs of the Applications it binds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bound {
    /// The bound Receive Locations this node takes.
    pub receive_locations: Vec<ConfiguredLocation>,
    /// The Receive Ports those Locations are at.
    pub receive_ports: Vec<BoundReceivePort>,
    /// The bound Send Ports this node takes, as the Send Locations they are.
    pub send_locations: Vec<ConfiguredLocation>,
    /// Those Send Ports as designed, with their policy.
    pub send_ports: Vec<DesignedSendPort>,
    /// Every Subscription of every bound Application.
    pub subscriptions: Vec<Subscription>,
    /// Every Send Port Group of every bound Application: the Send Ports a
    /// Subscription routed to the group reaches together.
    pub send_port_groups: Vec<SendPortGroup>,
    /// Every Send Port of every bound Application, taken here or not: a
    /// Message published on this node takes its place in the sequence of
    /// the Port it is bound for, whichever node sends it.
    pub designed_send_ports: Vec<DesignedSendPort>,
    /// Every Send Location this document holds that names a correlation
    /// set — its own and every binding's, taken here or not — by its name,
    /// with the set.
    pub send_location_sets: Vec<(String, String)>,
    /// The bound Work Processes this node runs, each as its design says
    /// it — its flow's `module`, `unit` and settings — and started.
    pub work_processes: Vec<WorkProcessConfiguration>,
}

/// What the bindings in `document` say wrong: a name, the section of that
/// name held and sound, every bound Location's node, name and address
/// present, and one binding per Location or ranked Send Port executor.
#[must_use]
pub fn binding_problems(document: &XmipConfigurationDocument) -> Vec<String> {
    let mut problems = Vec::new();
    let mut bound = BTreeSet::new();

    for binding in &document.applications {
        let application = &binding.name;
        if application.trim().is_empty() {
            problems.push("a bound Xmip Application requires a name".to_string());
        } else if !bound.insert(application.as_str()) {
            problems.push(format!(
                "the Xmip Application '{application}' is bound twice"
            ));
        }
        section_problems(document, application, &mut problems);

        let ranked: BTreeSet<_> = binding
            .send_ports
            .iter()
            .filter(|p| document.execution_priorities.contains_key(&p.node))
            .map(|p| &p.location.name)
            .collect();
        for (what, locations) in [
            ("Receive Location", &binding.receive_locations),
            ("Send Port", &binding.send_ports),
        ] {
            let mut seen = BTreeSet::new();
            for bound in locations {
                let name = &bound.location.name;
                if name.trim().is_empty() {
                    problems.push(format!("a bound {what} of '{application}' requires a name"));
                } else if !seen.insert((
                    name.as_str(),
                    if what == "Send Port" && ranked.contains(name) {
                        bound.node.as_str()
                    } else {
                        ""
                    },
                )) {
                    problems.push(format!("'{application}' binds the {what} '{name}' twice"));
                }
                if bound.node.trim().is_empty() {
                    problems.push(format!(
                        "the {what} '{name}' of '{application}' requires the node that takes it"
                    ));
                }
                if bound.location.address.trim().is_empty() {
                    problems.push(format!(
                        "the {what} '{name}' of '{application}' requires an address"
                    ));
                }
            }
        }
        bound_work_process::problems(application, &binding.work_processes, &mut problems);
    }

    problems
}

/// The `[[xmip_applications]]` section of `document` named `name`.
#[must_use]
pub fn section<'a>(
    document: &'a XmipConfigurationDocument,
    name: &str,
) -> Option<&'a ApplicationSection> {
    document
        .xmip_applications
        .iter()
        .find(|section| section.name() == name)
}

/// A binding binds the section of its name: it must be there, read as an
/// Application and be sound.
fn section_problems(
    document: &XmipConfigurationDocument,
    application: &str,
    problems: &mut Vec<String>,
) {
    let Some(found) = section(document, application) else {
        problems.push(format!(
            "the configuration binds the Xmip Application '{application}' and holds no \
             [[xmip_applications]] '{application}'"
        ));
        return;
    };
    match found.application() {
        Ok(design) => problems.extend(
            design
                .problems()
                .into_iter()
                .map(|problem| format!("Xmip Application '{application}': {problem}")),
        ),
        Err(error) => problems.push(error),
    }
}

/// Join the node's bindings to the Applications it was given and take what
/// this node runs: the bound Locations and Work Processes whose `node` is
/// this node's name, the Receive Ports those Locations are at and the Send
/// Ports they are, and every Subscription and Send Port Group of every
/// bound Application.
///
/// # Errors
/// Every problem found, one sentence each: a binding's own
/// ([`binding_problems`]), the Parties' ([`crate::party::problems`]), a
/// Receive Location accepting a Party none declares
/// ([`crate::party::accepted_problems`]), an Application the node binds and
/// was not given,
/// a bound Application's own problems, a Location or Work Process it does
/// not declare, a Subscription, Location or Work Process name two of
/// them share on this node, and whose identities a Send Location presents
/// where that cannot be said ([`crate::presenting::problems`]).
pub fn bind(
    document: &XmipConfigurationDocument,
    applications: &[XmipApplication],
) -> Result<Bound, Vec<String>> {
    let mut problems = binding_problems(document);
    problems.extend(crate::party::problems(&document.parties));
    let bound_receives = document.applications.iter().flat_map(|binding| {
        binding
            .receive_locations
            .iter()
            .map(|bound| &bound.location)
    });
    for location in document.receive_locations.iter().chain(bound_receives) {
        problems.extend(crate::party::accepted_problems(&document.parties, location));
    }
    let node = &document.service.node_name;
    let mut bound = Bound::default();

    for binding in &document.applications {
        let name = &binding.name;
        let Some(application) = applications.iter().find(|a| &a.name == name) else {
            problems.push(format!(
                "the node binds the Xmip Application '{name}', which it was not given"
            ));
            continue;
        };

        for problem in application.problems() {
            problems.push(format!("Xmip Application '{name}': {problem}"));
        }

        let receive = taken(
            &binding.receive_locations,
            &application.receive_locations,
            |design| design.name.as_str(),
            node,
        );
        let send = taken(
            &binding.send_ports,
            &application.send_ports,
            |design| design.name.as_str(),
            node,
        );
        let (processes, unprocessed) =
            bound_work_process::taken(&binding.work_processes, &application.work_processes, node);
        for port in &send.designs {
            if let Err(why) = crate::execution::check(
                document,
                application,
                crate::placed::Placed::Send,
                &port.name,
                &port.requires,
            ) {
                problems.push(why);
            }
        }
        for work in &application.work_processes {
            if binding
                .work_processes
                .iter()
                .any(|b| b.node == *node && b.name == work.name)
                && let Err(why) = crate::execution::check(
                    document,
                    application,
                    crate::placed::Placed::Process,
                    &work.name,
                    &work.requires,
                )
            {
                problems.push(why);
            }
        }
        for (what, undeclared) in [
            ("Receive Location", &receive.undeclared),
            ("Send Port", &send.undeclared),
            ("Work Process", &unprocessed),
        ] {
            for wanted in undeclared {
                problems.push(format!(
                    "the node binds the {what} '{wanted}' of '{name}', which '{name}' does not \
                     declare"
                ));
            }
        }
        bound.receive_locations.extend(receive.locations);
        bound.send_locations.extend(send.locations);
        bound.work_processes.extend(processes);
        let (receive, send): (Vec<&DesignedReceiveLocation>, Vec<&DesignedSendPort>) =
            (receive.designs, send.designs);

        for port in &application.receive_ports {
            let at: Vec<DesignedReceiveLocation> = receive
                .iter()
                .filter(|design| design.receive_port.as_deref() == Some(port.name.as_str()))
                .map(|design| (*design).clone())
                .collect();
            if !at.is_empty() {
                bound.receive_ports.push(BoundReceivePort {
                    application: name.clone(),
                    name: port.name.clone(),
                    correlation: port.correlation.clone(),
                    allow_large_message: port.allow_large_message,
                    receive_locations: at,
                });
            }
        }
        bound.send_ports.extend(send.into_iter().cloned());
        bound
            .subscriptions
            .extend(application.subscriptions.iter().cloned());
        bound
            .send_port_groups
            .extend(application.send_port_groups.iter().cloned());
        bound
            .designed_send_ports
            .extend(application.send_ports.iter().cloned());
    }
    bound.send_location_sets = crate::correlation::send_location_sets(document);
    for location in crate::correlation::receive_location_sets(document) {
        problems.push(format!(
            "the Receive Location '{location}' names a Correlation where it is bound; a \
             Receive Location names its set in its Application's design"
        ));
    }

    once_on_the_node(document, &bound, &mut problems);
    problems.extend(crate::presenting::problems(document, &bound));

    if problems.is_empty() {
        Ok(bound)
    } else {
        Err(problems)
    }
}

/// What a node takes of the bound Locations of one kind.
struct Taken<'a, T> {
    /// The bound Locations whose `node` is this node.
    locations: Vec<ConfiguredLocation>,
    /// Their designs, in the same order.
    designs: Vec<&'a T>,
    /// The names bound that the Application does not declare.
    undeclared: Vec<String>,
}

fn taken<'a, T>(
    locations: &[BoundLocation],
    declared: &'a [T],
    name_of: impl Fn(&T) -> &str,
    node: &str,
) -> Taken<'a, T> {
    let mut taken = Taken {
        locations: Vec::new(),
        designs: Vec::new(),
        undeclared: Vec::new(),
    };
    for location in locations {
        let wanted = location.location.name.as_str();
        match declared.iter().find(|design| name_of(design) == wanted) {
            Some(design) if location.node == node => {
                taken.locations.push(location.location.clone());
                taken.designs.push(design);
            }
            Some(_) => {}
            None => taken.undeclared.push(wanted.to_owned()),
        }
    }
    taken
}

/// A Subscription id, and a Location name at each stage, is one thing on a
/// node: two bound Applications, or an Application and the node itself,
/// may not both use it there.
fn once_on_the_node(
    document: &XmipConfigurationDocument,
    bound: &Bound,
    problems: &mut Vec<String>,
) {
    let subscriptions = bound.subscriptions.iter().map(|s| s.id.as_str());
    let receive = document
        .receive_locations
        .iter()
        .chain(&bound.receive_locations);
    let send = document.send_locations.iter().chain(&bound.send_locations);
    let processes = document.work_processes.iter().chain(&bound.work_processes);

    for (what, names) in [
        ("Subscription", subscriptions.collect::<Vec<_>>()),
        (
            "Receive Location",
            receive.map(|l| l.name.as_str()).collect(),
        ),
        ("Send Location", send.map(|l| l.name.as_str()).collect()),
        ("Work Process", processes.map(|p| p.name.as_str()).collect()),
    ] {
        let mut seen = BTreeSet::new();
        for name in names {
            if !seen.insert(name) {
                problems.push(format!("the {what} '{name}' is on this node twice"));
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fmt::Write as _;

    use super::*;
    use crate::fixture::test_cluster;
    use crate::parse_toml;

    /// The Orders Application as its section.
    pub(crate) const ORDERS: &str = r#"
[[xmip_applications]]
name = "Orders"

[[xmip_applications.receive_ports]]
name = "Orders"

[[xmip_applications.receive_locations]]
name = "OrdersIn"
receive_port = "Orders"
depth = "light"

[[xmip_applications.send_ports]]
name = "Billing"

[[xmip_applications.subscriptions]]
id = "billing"
destination = { send-port = "Billing" }
filter = "MessageType = 'Order'"
"#;

    /// The test cluster's node at `place`, binding Orders: the first node
    /// takes the Receive Location, the second the Send Port.
    pub(crate) fn binding(place: usize) -> String {
        let cluster = test_cluster();
        let (first, second) = (&cluster.node(0).name, &cluster.node(1).name);
        format!(
            "[service]\nname = \"xmip\"\ncluster_name = \"{}\"\nnode_name = \"{}\"\n\n\
             [[applications]]\nname = \"Orders\"\n\n\
             [[applications.receive_locations]]\nname = \"OrdersIn\"\nnode = \"{first}\"\n\
             start = true\n\
             address = \"/var/xmip/in/orders\"\nsecret = \"orders-in\"\n\n\
             [[applications.send_ports]]\nname = \"Billing\"\nnode = \"{second}\"\n\
             start = true\n\
             address = \"https://billing.example/orders\"\n{ORDERS}",
            cluster.name,
            cluster.node(place).name
        )
    }

    fn node(text: &str) -> XmipConfigurationDocument {
        parse_toml(text).expect("reads")
    }

    fn orders(document: &XmipConfigurationDocument) -> XmipApplication {
        section(document, "Orders")
            .expect("held")
            .application()
            .expect("reads")
    }

    #[test]
    fn only_a_ranked_send_port_can_bind_multiple_distinct_executors() {
        let mut document = node(&binding(0));
        let mut other = document.applications[0].send_ports[0].clone();
        let primary = other.node.clone();
        other.node = document.service.node_name.clone();
        document.applications[0].send_ports.push(other.clone());
        document.execution_priorities.insert("unrelated".into(), 5);
        assert!(
            binding_problems(&document)
                .iter()
                .any(|e| e.contains("twice"))
        );
        document.execution_priorities.insert(primary, 2);
        assert_eq!(binding_problems(&document), [] as [String; 0]);
        document.applications[0].send_ports.push(other);
        assert!(
            binding_problems(&document)
                .iter()
                .any(|e| e.contains("twice"))
        );
    }

    #[test]
    fn a_binding_binds_what_this_node_takes_and_every_subscription() {
        let first = node(&binding(0));
        assert!(
            binding_problems(&first).is_empty(),
            "{:?}",
            binding_problems(&first)
        );

        let bound = bind(&first, &[orders(&first)]).expect("binds");

        assert_eq!(bound.receive_locations.len(), 1);
        assert_eq!(bound.receive_locations[0].name, "OrdersIn");
        assert_eq!(bound.receive_locations[0].address, "/var/xmip/in/orders");
        assert_eq!(
            bound.receive_locations[0].secret.as_deref(),
            Some("orders-in")
        );
        assert_eq!(bound.receive_ports.len(), 1);
        assert_eq!(bound.receive_ports[0].name, "Orders");
        assert_eq!(bound.receive_ports[0].receive_locations[0].name, "OrdersIn");
        assert!(bound.send_locations.is_empty(), "the second node takes it");
        assert_eq!(bound.send_ports, [] as [DesignedSendPort; 0]);
        assert_eq!(bound.subscriptions.len(), 1);
        assert_eq!(bound.subscriptions[0].id, "billing");

        let second = node(&binding(1));
        let bound = bind(&second, &[orders(&second)]).expect("binds on the second");
        assert_eq!(bound.receive_locations, [] as [ConfiguredLocation; 0]);
        assert_eq!(bound.receive_ports, [] as [BoundReceivePort; 0]);
        assert_eq!(bound.send_locations[0].name, "Billing");
        assert_eq!(bound.send_ports[0].name, "Billing");
    }

    #[test]
    fn a_bound_location_refuses_a_key_it_does_not_read() {
        let text = binding(0).replace(
            "secret = \"orders-in\"\n",
            "secret = \"orders-in\"\ntransport = \"xmip-core-transport-file\"\n",
        );
        let refused = parse_toml(&text).expect_err("the address chooses the transport");
        assert!(refused.contains("unknown field `transport`"), "{refused}");
    }

    #[test]
    fn a_bound_applications_send_port_groups_come_with_its_subscriptions() {
        let text = format!(
            "{}\n[[xmip_applications.send_port_groups]]\nname = \"Everyone\"\n\
             send_ports = [\"Billing\"]\n",
            binding(0)
        );
        let first = node(&text);

        let bound = bind(&first, &[orders(&first)]).expect("binds");

        assert_eq!(bound.send_port_groups.len(), 1);
        assert_eq!(bound.send_port_groups[0].send_ports, ["Billing"]);
    }

    #[test]
    fn an_application_not_given_is_refused() {
        let first = node(&binding(0));
        let problems = bind(&first, &[]).expect_err("refused");

        assert_eq!(
            problems,
            ["the node binds the Xmip Application 'Orders', which it was not given"]
        );
    }

    #[test]
    fn a_location_the_application_does_not_declare_is_refused() {
        let first = node(&binding(0).replacen("name = \"OrdersIn\"", "name = \"Drop\"", 1));
        let problems = bind(&first, &[orders(&first)]).expect_err("refused");

        assert_eq!(
            problems,
            [
                "the node binds the Receive Location 'Drop' of 'Orders', which 'Orders' does not \
              declare"
            ]
        );
    }

    #[test]
    fn a_bound_location_without_its_node_is_refused_by_the_reading() {
        let first = test_cluster().node(0).name.clone();
        let source = binding(0).replacen(&format!("node = \"{first}\"\n"), "", 1);
        let error = parse_toml(&source).expect_err("node is required");

        assert!(error.contains("node"), "{error}");
    }

    #[test]
    fn a_node_binding_nothing_reads_as_before() {
        let text = binding(0);
        let first = node(text.split("[[applications]]").next().expect("head"));

        assert_eq!(first.applications, [] as [ApplicationBinding; 0]);
        assert_eq!(
            bind(&first, &[]).expect("nothing to bind"),
            Bound::default()
        );
    }

    /// [`binding`] with the Work Process "Confirm" designed, calling a
    /// unit with a setting, and bound to the test cluster's nodes at
    /// `bound`.
    fn with_work_process(place: usize, bound: &[usize]) -> String {
        let cluster = test_cluster();
        let mut binds = String::new();
        for at in bound {
            write!(
                binds,
                "[[applications.work_processes]]\nname = \"Confirm\"\nnode = \"{}\"\n",
                cluster.node(*at).name
            )
            .expect("a String takes what is written");
        }
        let design = "[[xmip_applications.work_processes]]\nname = \"Confirm\"\n\
                      module = \"confirming\"\nunit = \"confirm\"\n\
                      [xmip_applications.work_processes.settings]\nlimit = \"3\"\n";
        binding(place).replacen(
            "\n[[xmip_applications]]",
            &format!("\n{binds}\n[[xmip_applications]]"),
            1,
        ) + design
    }

    #[test]
    fn a_bound_work_process_runs_its_design_on_each_node_it_is_bound_to() {
        for place in [0, 1] {
            let document = node(&with_work_process(place, &[0, 1]));
            let bound = bind(&document, &[orders(&document)]).expect("binds");
            let [process] = bound.work_processes.as_slice() else {
                panic!("one Work Process on each: {:?}", bound.work_processes);
            };
            assert_eq!(process.name, "Confirm");
            assert!(process.start, "a bound Work Process starts");
            assert_eq!(process.module.as_deref(), Some("confirming"));
            assert_eq!(process.unit.as_deref(), Some("confirm"));
            assert!(!process.settings.is_empty(), "its design's settings");
        }
        let elsewhere = node(&with_work_process(2, &[0, 1]));
        let bound = bind(&elsewhere, &[orders(&elsewhere)]).expect("binds");
        assert_eq!(bound.work_processes, [] as [WorkProcessConfiguration; 0]);
    }

    #[test]
    fn a_work_process_not_designed_or_bound_twice_to_a_node_is_refused() {
        let text = with_work_process(0, &[0]).replacen("name = \"Confirm\"", "name = \"Ship\"", 1);
        let first = node(&text);
        let problems = bind(&first, &[orders(&first)]).expect_err("refused");
        assert_eq!(
            problems,
            ["the node binds the Work Process 'Ship' of 'Orders', which 'Orders' does not declare"]
        );
        let twice = node(&with_work_process(0, &[0, 0]));
        let name = test_cluster().node(0).name.clone();
        assert_eq!(
            binding_problems(&twice),
            [format!(
                "'Orders' binds the Work Process 'Confirm' to the node '{name}' twice"
            )]
        );
        let own = with_work_process(0, &[0]).replacen(
            "\n[[applications]]",
            "\n[[work_processes]]\nname = \"Confirm\"\nstart = true\n\n[[applications]]",
            1,
        );
        let own = node(&own);
        let problems = bind(&own, &[orders(&own)]).expect_err("refused");
        assert_eq!(
            problems,
            ["the Work Process 'Confirm' is on this node twice"]
        );
    }

    #[test]
    fn a_missing_or_unsound_section_is_a_problem_of_the_binding() {
        let text = binding(0);
        let missing = binding_problems(&node(&text.replace(ORDERS, "")));
        assert_eq!(missing.len(), 1, "{missing:?}");
        assert!(
            missing[0].contains("no [[xmip_applications]] 'Orders'"),
            "{missing:?}"
        );

        let unsound = binding_problems(&node(
            &text.replace("[[xmip_applications.send_ports]]\nname = \"Billing\"\n", ""),
        ));
        assert_eq!(unsound.len(), 1, "{unsound:?}");
        assert!(
            unsound[0].starts_with("Xmip Application 'Orders': "),
            "{unsound:?}"
        );
    }
}
