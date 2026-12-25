//! One configuration walk for integration dependencies and the reverse index.
//! Keep only reference names and versions. Never copy credentials or settings.
use super::{Connected, Gap, Thing, connected};
use crate::placed::Placed;
use crate::placed::running::{Runs, runs};
use crate::{PartyConfiguration, XmipApplication, cluster, party, section};
use std::collections::{BTreeMap, BTreeSet};

/// Category and name keep identically named dependencies of different kinds apart.
pub type Key = (&'static str, String);
/// Node names where the dependency is required.
pub type Nodes = BTreeSet<String>;

#[derive(Debug, Default)]
pub struct Inventory {
    /// Every declared resource, including those with no consumers.
    pub resources: BTreeSet<Key>,
    pub nodes: Nodes,
    pub integrations: Vec<Integration>,
    /// Module name, then node, then configured manifest version.
    pub configured: BTreeMap<String, BTreeMap<String, String>>,
    pub consumers: BTreeMap<Key, BTreeSet<String>>,
}

#[derive(Debug)]
pub struct Integration {
    pub connected: Connected,
    pub parent: Option<String>,
    pub requires: BTreeMap<Key, Nodes>,
    pub nodes: Nodes,
}

/// Read only the selected environment. Preserve the file order and all diagnostic rows.
///
/// # Errors
/// Invalid TOML, ambiguous integration names or unreadable bindings.
pub fn read(source: &str) -> Result<Inventory, String> {
    let runs = runs(source)?;
    let parties = party::parties(source)?;
    let mut inventory = Inventory::default();
    for party in &parties {
        inventory.resources.insert(("Parties", party.name.clone()));
        for name in party.identities.iter().filter_map(|id| id.secret.as_ref()) {
            inventory.resources.insert(("Secrets", name.clone()));
        }
    }
    let mut modules = Vec::new();
    for (node, slice) in cluster::slices(source)? {
        inventory.nodes.insert(node.clone());
        let document = crate::parse_toml(&slice)?;
        let mut declare = |kind, name: &str| {
            inventory.resources.insert((kind, name.to_owned()));
        };
        for location in &document.receive_locations {
            declare("Receive Locations", &location.name);
        }
        for location in &document.send_locations {
            declare("Send Locations", &location.name);
        }
        for entry in &document.transformations {
            declare("Transformations", &entry.name);
        }
        for entry in &document.correlations {
            declare("Correlations", &entry.name);
        }
        let declared = document.modules;
        for module in &declared {
            declare("Modules", &module.name);
            inventory
                .configured
                .entry(module.name.clone())
                .or_default()
                .insert(node.clone(), module.manifest.identity.version.clone());
        }
        modules.push((node, declared));
    }
    let designs = section::applications(source)?;
    let mut parents = BTreeMap::new();
    for design in &designs {
        if parents
            .insert(design.name.clone(), design.parent_integration.clone())
            .is_some()
        {
            return Err(format!("Duplicate integration '{}'", design.name));
        }
    }
    for design in &designs {
        let mut connections = connected(design, &runs, &parties, &modules);
        let parent = parent_of(design, &parents, &mut connections.gaps);
        let mut one = Integration {
            nodes: connections
                .things
                .iter()
                .filter_map(|thing| match thing {
                    Thing::Node(name) => Some(name.clone()),
                    _ => None,
                })
                .collect(),
            connected: connections,
            parent,
            requires: BTreeMap::new(),
        };
        inventory
            .resources
            .insert(("Integrations", design.name.clone()));
        for (kind, steps) in steps(design) {
            for step in steps {
                inventory.resources.insert((kind, step.name.clone()));
            }
        }
        one.collect(design, &runs, &parties);
        inventory.resources.extend(one.requires.keys().cloned());
        // Unrouted destinations stay visible in the catalogue and in the gap report.
        for gap in &one.connected.gaps {
            let key = match gap {
                Gap::Unfed(Thing::WorkProcess(name)) => ("Work Processes", name.clone()),
                Gap::Unfed(Thing::SendPort(name)) => ("Send Ports", name.clone()),
                Gap::Unfed(Thing::SendPortGroup(name)) => ("Send Port Groups", name.clone()),
                _ => continue,
            };
            one.requires.remove(&key);
        }
        for key in one.requires.keys() {
            inventory
                .consumers
                .entry(key.clone())
                .or_default()
                .insert(design.name.clone());
        }
        inventory.integrations.push(one);
    }
    inventory.resolve();
    Ok(inventory)
}

fn parent_of(
    design: &XmipApplication,
    parents: &BTreeMap<String, Option<String>>,
    gaps: &mut Vec<Gap>,
) -> Option<String> {
    let mut at = design.parent_integration.as_ref()?;
    let mut seen = BTreeSet::new();
    while seen.insert(at) {
        match parents.get(at) {
            Some(Some(next)) => at = next,
            Some(None) => return design.parent_integration.clone(),
            None => {
                gaps.push(Gap::Unsound(format!("Unknown parent integration '{at}'")));
                return None;
            }
        }
    }
    gaps.push(Gap::Unsound(format!(
        "Integration hierarchy cycle through '{at}'"
    )));
    None
}

impl Inventory {
    fn resolve(&mut self) {
        let placed: BTreeMap<_, _> = self
            .integrations
            .iter()
            .map(|one| (one.connected.application.clone(), one.nodes.clone()))
            .collect();
        for one in &mut self.integrations {
            for ((kind, name), nodes) in &mut one.requires {
                if *kind == "Integrations" {
                    if let Some(target) = placed.get(name) {
                        nodes.clone_from(target);
                    } else {
                        one.connected
                            .gaps
                            .push(Gap::Unsound(format!("Unknown integration '{name}'")));
                    }
                }
            }
        }
    }
}

fn steps(design: &XmipApplication) -> [(&'static str, &[crate::StepEntry]); 5] {
    [
        ("Transformations", &design.transformations),
        ("Promotions", &design.promotions),
        ("Demotions", &design.demotions),
        ("Preparation Steps", &design.preparation_steps),
        ("Debatches", &design.debatches),
    ]
}

impl Integration {
    fn add(&mut self, kind: &'static str, name: &str, nodes: &Nodes) {
        self.requires
            .entry((kind, name.to_owned()))
            .or_default()
            .extend(nodes.iter().cloned());
    }

    fn party(
        &mut self,
        parties: &[PartyConfiguration],
        name: &str,
        nodes: &Nodes,
        purpose: xcore::Purpose,
        connection: Option<&str>,
    ) {
        self.add("Parties", name, nodes);
        if let Some(party) = parties.iter().find(|party| party.name == name) {
            if let Some(selected) = connection {
                if let Some(entry) = party.connections.iter().find(|item| item.name == selected) {
                    self.add("Secrets", &entry.secret, nodes);
                }
                return;
            }
            for identity in party.configured_for(purpose) {
                if let Some(secret) = &identity.secret {
                    self.add("Secrets", secret, nodes);
                }
            }
        }
    }

    fn collect(&mut self, design: &XmipApplication, runs: &Runs, parties: &[PartyConfiguration]) {
        let placed = |name: &str, kind| -> Nodes {
            runs.nodes(kind, &design.name, name)
                .into_iter()
                .map(str::to_owned)
                .collect()
        };
        for subscription in &design.subscriptions {
            self.add("Subscriptions", &subscription.id, &Nodes::new());
        }
        for other in &design.depends_on {
            self.add("Integrations", other, &Nodes::new());
        }
        for work in &design.work_processes {
            let nodes = placed(&work.name, Placed::Process);
            self.add("Work Processes", &work.name, &nodes);
            if let Some(module) = &work.module {
                self.add("Modules", module, &nodes);
            }
        }
        for port in &design.receive_ports {
            let nodes = design
                .receive_locations
                .iter()
                .filter(|item| item.receive_port.as_ref() == Some(&port.name))
                .flat_map(|item| placed(&item.name, Placed::Receive))
                .collect();
            self.add("Receive Ports", &port.name, &nodes);
            self.attach(port.contract.as_deref(), port.attached(), &nodes);
        }
        for location in &design.receive_locations {
            let nodes = placed(&location.name, Placed::Receive);
            self.add("Receive Locations", &location.name, &nodes);
            if let Some(name) = design.source_party(location) {
                self.add("Parties", name, &nodes);
            }
            self.attach(location.contract.as_deref(), location.attached(), &nodes);
        }
        for port in &design.send_ports {
            let nodes = placed(&port.name, Placed::Send);
            self.add("Send Ports", &port.name, &nodes);
            for location in port.leaves_by() {
                self.add("Send Locations", location, &nodes);
            }
            self.attach(None, port.attached(), &nodes);
            if let Some(name) = &port.party {
                self.party(parties, name, &nodes, xcore::Purpose::Send, None);
            }
        }
        for group in &design.send_port_groups {
            self.add("Send Port Groups", &group.name, &Nodes::new());
            if let Some(name) = &group.party {
                let nodes = group
                    .send_ports
                    .iter()
                    .flat_map(|port| placed(port, Placed::Send))
                    .collect();
                self.party(parties, name, &nodes, xcore::Purpose::Send, None);
            }
        }
        for running in &runs.running {
            if running.placement.application != design.name {
                continue;
            }
            let Some(bound) = &running.bound else {
                continue;
            };
            let nodes = Nodes::from([running.placement.node.clone()]);
            self.attach(bound.contract.as_deref(), bound.attached(), &nodes);
            if let Some(name) = &bound.from_party {
                self.add("Parties", name, &nodes);
            }
            if let Some(name) = &bound.party {
                self.party(
                    parties,
                    name,
                    &nodes,
                    xcore::Purpose::Send,
                    bound.connection.as_deref(),
                );
            }
            for name in &bound.accept.party {
                self.party(
                    parties,
                    name,
                    &nodes,
                    xcore::Purpose::Receive,
                    bound.connection.as_deref(),
                );
            }
            if let Some(secret) = &bound.secret {
                self.add("Secrets", secret, &nodes);
            }
        }
        for (kind, entries) in steps(design) {
            for step in entries {
                if let Some(nodes) = self.requires.get(&(kind, step.name.clone())).cloned() {
                    self.add("Modules", &step.module, &nodes);
                }
            }
        }
    }

    fn attach(
        &mut self,
        contract: Option<&str>,
        attached: crate::step::Attached<'_>,
        nodes: &Nodes,
    ) {
        for (kind, name) in [
            ("Contracts", contract),
            ("Transformations", attached.transform),
            ("Promotions", attached.promote),
            ("Demotions", attached.demote),
            ("Debatches", attached.debatch),
        ] {
            if let Some(name) = name {
                self.add(kind, name, nodes);
            }
        }
        for name in attached.prepare {
            self.add("Preparation Steps", name, nodes);
        }
    }
}
