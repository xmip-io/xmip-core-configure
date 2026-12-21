//! Requirements of a destination queue and priorities of its eligible workers.

use std::collections::{BTreeMap, BTreeSet};

use node::Requirement;
use route::Subscriber;
use toml::Table;

use crate::{XmipApplication, placed::Placed};

pub(crate) const PRIORITY: &str = "execution_priority";

pub(crate) fn priorities(nodes: &[(String, Table)]) -> Result<BTreeMap<String, u32>, String> {
    let mut result = BTreeMap::new();
    for (name, table) in nodes {
        if let Some(value) = table.get(PRIORITY) {
            let priority = value
                .as_integer()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| {
                    format!("[nodes.{name}] {PRIORITY} must be an unsigned 32-bit integer")
                })?;
            result.insert(name.clone(), priority);
        }
    }
    Ok(result)
}

impl XmipApplication {
    // Queues are shared by all subscriptions reaching the same destination.
    // A worker must be safe to run every item it can claim there.
    pub(crate) fn requirement(
        &self,
        kind: Placed,
        name: &str,
        base: &[String],
    ) -> Result<Requirement, String> {
        node::Capability::node_capabilities(base)?;
        let mut words: BTreeSet<_> = base.iter().cloned().collect();
        for subscription in &self.subscriptions {
            let reaches = match &subscription.destination {
                Subscriber::WorkProcess(work) => kind == Placed::Process && work == name,
                Subscriber::SendPort(port) => kind == Placed::Send && port == name,
                Subscriber::SendGroup(group) => {
                    kind == Placed::Send
                        && self
                            .send_port_groups
                            .iter()
                            .any(|g| g.name == *group && g.send_ports.iter().any(|p| p == name))
                }
            };
            if reaches {
                node::Capability::node_capabilities(&subscription.requires)?;
                words.extend(subscription.requires.iter().cloned());
            }
        }
        kind.requirement()
            .requiring(&words.into_iter().collect::<Vec<_>>())
    }
}

/// Check the actual executor as well as automatically generated placements.
/// A hand-written binding cannot grant a capability or change a role.
pub(crate) fn check(
    document: &crate::XmipConfigurationDocument,
    application: &XmipApplication,
    kind: Placed,
    name: &str,
    base: &[String],
) -> Result<(), String> {
    let requirement = application.requirement(kind, name, base)?;
    if requirement.required().is_empty() && document.execution_priorities.is_empty() {
        return Ok(());
    }
    let capability = node::Capability::parse(document.roles.as_deref().unwrap_or_default())?
        .with_declared(&document.capabilities)?;
    if !capability.satisfies(&requirement) {
        return Err(format!(
            "{} cannot execute {} '{name}' of '{}': requires {requirement:?}",
            document.service.node_name,
            kind.said(),
            application.name
        ));
    }
    Ok(())
}
