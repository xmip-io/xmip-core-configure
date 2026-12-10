//! How each Xmip Application of a cluster's file is connected within Xmip,
//! and every gap in it (ADR-0072, amendment 2026-11-11; the Dependency
//! Report, amendment 2026-12-09): each Receive Location at its Receive
//! Port, each Subscription to what it routes to, each Send Port Group to
//! its Send Ports, each Send Port to the Send Locations it leaves by, each
//! Work Process to the module that is its flow, and each piece of work to
//! the nodes it runs on ([`crate::placed::running`]). A gap is a gap,
//! reported every time (the owner, 2026-11-11: *There is no such thing as a
//! working installation. There is only working integrations, hence a gap is
//! a gap, report it*): what the file says makes a step unable to run or a
//! Message unable to reach it.
//!
//! Read from the file alone. A Subscription's filter is not judged by the
//! properties it reads: a Work Process sets properties no Receive Port
//! promotes, so only the running cluster shows a filter nothing satisfies.
//! Grouped by Application, as the file groups its routes, until the
//! integration is the file's unit (open problem 64).

use route::Subscriber;

use crate::application::XmipApplication;
use crate::party::PartyConfiguration;
use crate::placed::Placed;
use crate::placed::running::{Runs, runs};
use crate::{ModuleConfiguration, cluster, party, section};

/// Something an Application connects, by its kind and name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Thing {
    ReceiveLocation(String),
    ReceivePort(String),
    Subscription(String),
    WorkProcess(String),
    SendPortGroup(String),
    SendPort(String),
    SendLocation(String),
    Module(String),
    Node(String),
}

impl Thing {
    /// What it is called: `Receive Location`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::ReceiveLocation(_) => "Receive Location",
            Self::ReceivePort(_) => "Receive Port",
            Self::Subscription(_) => "Subscription",
            Self::WorkProcess(_) => "Work Process",
            Self::SendPortGroup(_) => "Send Port Group",
            Self::SendPort(_) => "Send Port",
            Self::SendLocation(_) => "Send Location",
            Self::Module(_) => "module",
            Self::Node(_) => "node",
        }
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::ReceiveLocation(name)
            | Self::ReceivePort(name)
            | Self::Subscription(name)
            | Self::WorkProcess(name)
            | Self::SendPortGroup(name)
            | Self::SendPort(name)
            | Self::SendLocation(name)
            | Self::Module(name)
            | Self::Node(name) => name,
        }
    }

    /// It in a sentence: `the Receive Location 'Orders in'`.
    #[must_use]
    pub fn said(&self) -> String {
        format!("the {} '{}'", self.kind(), self.name())
    }

    /// The work it is in `placed`'s list, where it is work a node takes.
    const fn placed(&self) -> Option<Placed> {
        match self {
            Self::ReceiveLocation(_) => Some(Placed::Receive),
            Self::SendPort(_) => Some(Placed::Send),
            Self::WorkProcess(_) => Some(Placed::Process),
            _ => None,
        }
    }
}

/// What makes a step of an Application unable to run, or a Message unable
/// to reach it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Gap {
    /// The design itself is unusable, as its node refuses it at start: the
    /// sentence its reading says ([`XmipApplication::problems`]).
    Unsound(String),
    /// No node takes the work: the placement's sentence refusing it.
    Untaken { thing: Thing, refused: String },
    /// No Subscription routes to it, so nothing reaches it.
    Unfed(Thing),
    /// A Work Process's node is given no module of the name its design
    /// names, or the module declares no unit of that name.
    NoModule {
        work_process: String,
        module: String,
        unit: Option<String>,
        node: String,
    },
    /// A Party a Send Port or Send Port Group names presents nothing: none
    /// is declared, or it holds no identity for send.
    NoParty {
        thing: Thing,
        party: String,
        why: &'static str,
    },
}

/// One Application: how it is connected, and its gaps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connected {
    pub application: String,
    /// Everything it connects, each once, in the order met.
    pub things: Vec<Thing>,
    /// Each connection, from what a Message or a step leaves to what it
    /// reaches or needs.
    pub links: Vec<(Thing, Thing)>,
    pub gaps: Vec<Gap>,
}

/// How each Application of the cluster's file `cluster` is connected, in
/// the file's order.
///
/// # Errors
/// Where the file does not read or slice, or its Applications, nodes or
/// Parties do not read.
pub fn of(cluster: &str) -> Result<Vec<Connected>, String> {
    let runs = runs(cluster)?;
    let parties = party::parties(cluster)?;
    let mut modules: Vec<(String, Vec<ModuleConfiguration>)> = Vec::new();
    for (node, slice) in cluster::slices(cluster)? {
        modules.push((node, crate::parse_toml(&slice)?.modules));
    }
    Ok(section::applications(cluster)?
        .iter()
        .map(|application| connected(application, &runs, &parties, &modules))
        .collect())
}

/// One Application, `runs` saying where its work runs, `parties` the
/// Parties the file declares and `modules` the modules each node is given.
fn connected(
    application: &XmipApplication,
    runs: &Runs,
    parties: &[PartyConfiguration],
    modules: &[(String, Vec<ModuleConfiguration>)],
) -> Connected {
    let mut walk = Walk::default();
    walk.gaps
        .extend(application.problems().into_iter().map(Gap::Unsound));
    for location in &application.receive_locations {
        let from = Thing::ReceiveLocation(location.name.clone());
        if let Some(port) = &location.receive_port {
            walk.link(from.clone(), Thing::ReceivePort(port.clone()));
        }
        walk.thing(from);
    }
    for subscription in &application.subscriptions {
        let from = Thing::Subscription(subscription.id.clone());
        walk.link(from, destination(&subscription.destination));
    }
    for group in &application.send_port_groups {
        let from = Thing::SendPortGroup(group.name.clone());
        for port in &group.send_ports {
            walk.link(from.clone(), Thing::SendPort(port.clone()));
        }
        walk.thing(from.clone());
        walk.party(parties, from, group.party.as_deref());
    }
    for port in &application.send_ports {
        let from = Thing::SendPort(port.name.clone());
        for location in port.leaves_by() {
            walk.link(from.clone(), Thing::SendLocation(location.to_string()));
        }
        walk.party(parties, from, port.party.as_deref());
    }
    for process in &application.work_processes {
        let from = Thing::WorkProcess(process.name.clone());
        if let Some(module) = &process.module {
            walk.link(from.clone(), Thing::Module(module.clone()));
            for node in runs.nodes(Placed::Process, &application.name, &process.name) {
                walk.module(modules, process, module, node);
            }
        }
        walk.thing(from);
    }
    walk.fed(application);
    walk.taken(application, runs);
    Connected {
        application: application.name.clone(),
        things: walk.things,
        links: walk.links,
        gaps: walk.gaps,
    }
}

/// What a Subscription routes to.
fn destination(destination: &Subscriber) -> Thing {
    let name = destination.name().to_string();
    match destination {
        Subscriber::WorkProcess(_) => Thing::WorkProcess(name),
        Subscriber::SendPort(_) => Thing::SendPort(name),
        Subscriber::SendGroup(_) => Thing::SendPortGroup(name),
    }
}

/// What a walk over one Application has met.
#[derive(Default)]
struct Walk {
    things: Vec<Thing>,
    links: Vec<(Thing, Thing)>,
    gaps: Vec<Gap>,
}

impl Walk {
    fn thing(&mut self, thing: Thing) {
        if !self.things.contains(&thing) {
            self.things.push(thing);
        }
    }

    fn link(&mut self, from: Thing, to: Thing) {
        self.thing(from.clone());
        self.thing(to.clone());
        self.links.push((from, to));
    }

    /// The Party `thing` names, where it presents nothing.
    fn party(&mut self, parties: &[PartyConfiguration], thing: Thing, named: Option<&str>) {
        let Some(party) = named else { return };
        if let Some(why) = crate::presenting::sending(parties, party) {
            self.gaps.push(Gap::NoParty {
                thing,
                party: party.to_string(),
                why,
            });
        }
    }

    /// The Work Process `process`, on `node`, given its module `module` and
    /// the unit it names, or not.
    fn module(
        &mut self,
        modules: &[(String, Vec<ModuleConfiguration>)],
        process: &crate::DesignedWorkProcess,
        module: &str,
        node: &str,
    ) {
        let given = modules
            .iter()
            .find(|(held, _)| held == node)
            .and_then(|(_, given)| given.iter().find(|one| one.name == module));
        let unit = process.unit.as_deref();
        let found = given.is_some_and(|given| unit.is_none_or(|unit| given.unit(unit).is_some()));
        if !found {
            self.gaps.push(Gap::NoModule {
                work_process: process.name.clone(),
                module: module.to_string(),
                unit: given.and(unit).map(str::to_string),
                node: node.to_string(),
            });
        }
        self.link(
            Thing::WorkProcess(process.name.clone()),
            Thing::Node(node.to_string()),
        );
    }

    /// Each Send Port, Send Port Group and Work Process no Subscription
    /// routes to, a Send Port fed through a Group it is in counting as fed.
    fn fed(&mut self, application: &XmipApplication) {
        let routed: Vec<Thing> = application
            .subscriptions
            .iter()
            .map(|subscription| destination(&subscription.destination))
            .collect();
        let grouped = |port: &str| {
            application.send_port_groups.iter().any(|group| {
                group.send_ports.iter().any(|member| member == port)
                    && routed.contains(&Thing::SendPortGroup(group.name.clone()))
            })
        };
        let candidates = application
            .send_ports
            .iter()
            .filter(|port| !grouped(&port.name))
            .map(|port| Thing::SendPort(port.name.clone()))
            .chain(
                application
                    .send_port_groups
                    .iter()
                    .map(|group| Thing::SendPortGroup(group.name.clone())),
            )
            .chain(
                application
                    .work_processes
                    .iter()
                    .map(|process| Thing::WorkProcess(process.name.clone())),
            );
        for thing in candidates {
            if !routed.contains(&thing) {
                self.gaps.push(Gap::Unfed(thing));
            }
        }
    }

    /// Each piece of work on the nodes it runs on, and each no node takes.
    fn taken(&mut self, application: &XmipApplication, runs: &Runs) {
        let work: Vec<Thing> = self
            .things
            .iter()
            .filter(|thing| thing.placed().is_some())
            .cloned()
            .collect();
        for thing in work {
            let Some(placed) = thing.placed() else {
                continue;
            };
            let nodes = runs.nodes(placed, &application.name, thing.name());
            for node in &nodes {
                let link = (thing.clone(), Thing::Node((*node).to_string()));
                if !self.links.contains(&link) {
                    self.link(link.0, link.1);
                }
            }
            let refused = runs.refused.iter().find(|(_, works)| {
                works.iter().any(|one| {
                    one.placed == placed
                        && one.application == application.name
                        && one.name == thing.name()
                })
            });
            if let Some((sentence, _)) = refused {
                self.gaps.push(Gap::Untaken {
                    thing,
                    refused: sentence.clone(),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
