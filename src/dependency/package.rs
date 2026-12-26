//! Offline design promotion. Environment bindings and credentials stay at the site.
//! Import produces a candidate configuration. Activation is a separate operation.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::inventory;
use crate::{ApplicationSection, Correlation, Declarations, XmipApplication};

mod conflicts;
mod stage;
pub use stage::stage;
mod preprocess;
mod profile;
mod screen;
pub use preprocess::preprocess;
mod variables;
pub use profile::{bindings, import_with_bindings};
use screen::Known;
pub use variables::import_with_variables;

#[cfg(test)]
mod tests;

#[derive(Default, Deserialize, Serialize)]
struct Designs {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    correlations: Vec<Correlation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    xmip_applications: Vec<ApplicationSection>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Package {
    format: u32,
    root: String,
    modules: BTreeMap<String, BTreeSet<String>>,
    requirements: BTreeMap<String, BTreeSet<String>>,
    correlations: Vec<Correlation>,
    xmip_applications: Vec<ApplicationSection>,
}

fn read<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    toml::from_str(text).map_err(|error| unread(text, &error))
}

/// Why a document does not read, by its line and never the line itself,
/// which may hold what must not be printed.
fn unread(text: &str, error: &toml::de::Error) -> String {
    let before = error.span().and_then(|at| text.get(..at.start));
    let line = before.map_or(1, |before| before.matches('\n').count() + 1);
    format!("Line {line}: {}", error.message())
}

fn write(value: &impl Serialize) -> Result<String, String> {
    toml::to_string(value).map_err(|error| error.to_string())
}

type Names = BTreeSet<String>;

fn closure(designs: &[XmipApplication], root: &str) -> Result<Names, String> {
    let mut by_name = BTreeMap::new();
    let mut children = BTreeMap::<_, Vec<_>>::new();
    for design in designs {
        if by_name.insert(design.name.as_str(), design).is_some() {
            return Err(format!("Duplicate Integration '{}'", design.name));
        }
        if let Some(parent) = &design.parent_integration {
            children
                .entry(parent.as_str())
                .or_default()
                .push(design.name.as_str());
        }
    }
    let mut pending = vec![root];
    let mut selected = Names::new();
    while let Some(name) = pending.pop() {
        if !selected.insert(name.to_owned()) {
            continue;
        }
        let design = by_name
            .get(name)
            .ok_or_else(|| format!("Missing Integration '{name}'"))?;
        pending.extend(design.depends_on.iter().map(String::as_str));
        if let Some(nested) = children.get(name) {
            pending.extend(nested);
        }
    }
    // Topological elimination catches explicit dependency cycles. Containment
    // is checked separately: a child may legitimately use its parent's work.
    for hierarchy in [true, false] {
        let mut left = selected.clone();
        while !left.is_empty() {
            let count = left.len();
            for name in &selected {
                let one = by_name[name.as_str()];
                let ready = if hierarchy {
                    one.parent_integration.iter().all(|p| !left.contains(p))
                } else {
                    one.depends_on.iter().all(|p| !left.contains(p))
                };
                if ready {
                    left.remove(name);
                }
            }
            if left.len() == count {
                return Err(format!("Integration cycle involving {left:?}"));
            }
        }
    }
    Ok(selected)
}

fn references(design: &XmipApplication, modules: &mut Names, sets: &mut Names) {
    for step in crate::step::Steps::of_application(design)
        .lists
        .into_iter()
        .flatten()
    {
        modules.insert(step.module.clone());
    }
    for work in &design.work_processes {
        modules.extend(work.module.iter().cloned());
        sets.extend(work.correlation.iter().cloned());
    }
    for port in &design.receive_ports {
        sets.extend(port.correlation.iter().cloned());
    }
    for location in &design.receive_locations {
        sets.extend(location.correlation.iter().cloned());
    }
    for port in &design.send_ports {
        sets.extend(port.correlation.iter().cloned());
    }
    for group in &design.send_port_groups {
        sets.extend(group.correlation.iter().cloned());
    }
}

fn selected_sets(all: Vec<Correlation>, mut required: Names) -> Result<Vec<Correlation>, String> {
    let mut selected = Vec::new();
    let wanted = required.clone();
    for entry in all {
        if wanted.contains(&entry.name) {
            if !required.remove(&entry.name) {
                return Err(format!("Duplicate Correlation '{}'", entry.name));
            }
            selected.push(entry);
        }
    }
    if !required.is_empty() {
        return Err(format!("Missing Correlations {required:?}"));
    }
    Ok(selected)
}

/// Export the selected Integration, descendants, shared designs and requirements.
///
/// # Errors
/// A missing reference, ambiguous design or dependency cycle prevents export,
/// and so does a setting `declared` and the source's modules do not cover.
pub fn export(source: &str, root: &str, declared: &Declarations) -> Result<String, String> {
    let inventory = inventory::read(source)?;
    let document: Designs = read(source)?;
    let designs = crate::applications(source)?;
    let selected = closure(&designs, root)?;
    profile::check_site(source, &selected)?;
    let mut names = Names::new();
    let mut sets = Names::new();
    let mut requirements = BTreeMap::<String, Names>::new();
    for design in &designs {
        if selected.contains(&design.name) {
            references(design, &mut names, &mut sets);
        }
    }
    for integration in inventory.integrations {
        if selected.contains(&integration.connected.application) {
            for (kind, name) in integration.requires.into_keys() {
                if kind == "Secrets" {
                    continue;
                }
                if kind == "Modules" {
                    names.insert(name);
                } else {
                    requirements
                        .entry(kind.to_owned())
                        .or_default()
                        .insert(name);
                }
            }
        }
    }
    let mut modules = BTreeMap::new();
    for name in names {
        let versions = inventory
            .configured
            .get(&name)
            .into_iter()
            .flat_map(|per_node| per_node.values().cloned())
            .collect();
        modules.insert(name, versions);
    }
    let package = Package {
        format: 1,
        root: root.to_owned(),
        modules,
        requirements,
        correlations: selected_sets(document.correlations, sets)?,
        xmip_applications: document
            .xmip_applications
            .into_iter()
            .filter(|section| selected.contains(section.name()))
            .collect(),
    };
    let output = write(&package)?;
    Known::of(&screen::table(source)?, declared).portable(&screen::table(&output)?)?;
    Ok(output)
}

/// Stage a merge without modifying the target file or its bindings.
///
/// # Errors
/// Reject malformed packages, unrelated designs, conflicting definitions and
/// a setting `declared` and the target's modules do not cover.
pub fn import(target: &str, text: &str, declared: &Declarations) -> Result<String, String> {
    Known::of(&screen::table(target)?, declared).portable(&screen::table(text)?)?;
    let package: Package = read(text)?;
    if package.format != 1 {
        return Err(format!(
            "Unsupported Integration package format {}",
            package.format
        ));
    }
    let designs = crate::applications(text)?;
    let selected = closure(&designs, &package.root)?;
    if selected.len() != designs.len() {
        return Err("Package contains unrelated Integrations".into());
    }
    profile::check_site(target, &selected)?;
    let existing: Designs = read(target)?;
    let installed = inventory::read(target)?;
    let parties = crate::party::parties(target)?;
    let mut conflicts = Vec::new();
    let mut add = Designs::default();
    let mut sets = Names::new();
    let mut modules = Names::new();
    for (design, section) in designs.iter().zip(package.xmip_applications) {
        references(design, &mut modules, &mut sets);
        for location in &design.receive_locations {
            profile::require_source(&parties, design.source_party(location))?;
        }
        let ports = design
            .send_ports
            .iter()
            .filter_map(|port| port.party.as_deref());
        let groups = design
            .send_port_groups
            .iter()
            .filter_map(|group| group.party.as_deref());
        for party in ports.chain(groups) {
            profile::require_party(&parties, party, xcore::Purpose::Send)?;
        }
        if let Some(old) = existing
            .xmip_applications
            .iter()
            .find(|old| old.name() == section.name())
        {
            if old.application()? != *design {
                conflicts.push(conflicts::changed(
                    "Integration",
                    section.name(),
                    &old.application()?,
                    design,
                )?);
            }
        } else {
            add.xmip_applications.push(section);
        }
    }
    if sets.len() != package.correlations.len() {
        return Err("Inconsistent Correlation list".into());
    }
    for set in selected_sets(package.correlations, sets)? {
        if let Some(old) = existing
            .correlations
            .iter()
            .find(|old| old.name == set.name)
        {
            if *old != set {
                conflicts.push(conflicts::changed("Correlation", &set.name, old, &set)?);
            }
        } else {
            add.correlations.push(set);
        }
    }
    for name in modules {
        let required = package
            .modules
            .get(&name)
            .ok_or_else(|| format!("Missing module requirement '{name}'"))?;
        let versions: Names = installed
            .configured
            .get(&name)
            .into_iter()
            .flat_map(|found| found.values().cloned())
            .collect();
        if versions.is_empty() || (!required.is_empty() && *required != versions) {
            conflicts.push(format!(
                "Module '{name}' requires {required:?}, target has {versions:?}"
            ));
        }
    }
    if !conflicts.is_empty() {
        return Err(conflicts.join("\n"));
    }
    let mut candidate = target.to_owned();
    if !add.xmip_applications.is_empty() || !add.correlations.is_empty() {
        candidate.push_str("\n\n");
        candidate.push_str(&write(&add)?);
    }
    let merged = crate::applications(&candidate)?;
    closure(&merged, &package.root)?;
    for design in &designs {
        if let Some(parent) = &design.parent_integration
            && !merged.iter().any(|entry| entry.name == *parent)
        {
            return Err(format!("Missing parent Integration '{parent}'"));
        }
    }
    inventory::read(&candidate)?;
    Ok(candidate)
}
