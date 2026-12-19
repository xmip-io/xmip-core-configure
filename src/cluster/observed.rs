//! Names needed for Storage-backed monitoring, without executable Application sections.

use std::collections::BTreeSet;

use node::{Capability, NodeRole};
use toml::{Table, Value};

pub(super) fn insert(table: &mut Table) {
    let roles = table
        .get("roles")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let roles = NodeRole::declared(roles).unwrap_or_default();
    let capability = Capability::of(&roles);
    if !capability.gathers() && !roles.contains(&NodeRole::Storage) {
        return;
    }
    let mut names = BTreeSet::new();
    collect(table.get("work_processes"), &mut names);
    if let Some(applications) = table.get("xmip_applications").and_then(Value::as_array) {
        for application in applications {
            collect(application.get("work_processes"), &mut names);
        }
    }
    table.insert(
        "observed_work_processes".to_string(),
        Value::Array(names.into_iter().map(Value::String).collect()),
    );
}

fn collect(entries: Option<&Value>, names: &mut BTreeSet<String>) {
    if let Some(entries) = entries.and_then(Value::as_array) {
        for entry in entries {
            if let Some(name) = entry.get("name").and_then(Value::as_str) {
                names.insert(name.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn observer_names_survive_slicing_without_executable_application_sections() {
        let names = crate::fixture::test_cluster();
        let (observer, worker) = (&names.node(0).name, &names.node(1).name);
        let text = format!(
            "[service]\nname = \"xmip\"\ncluster_name = \"{}\"\n\
            [nodes.{observer}]\nroles = \"monitoring\"\n\
            [nodes.{worker}]\nroles = \"work-processing\"\n\
            [[xmip_applications]]\nname = \"Orders\"\n\
            [[xmip_applications.work_processes]]\nname = \"Approval\"\n\
            module = \"orders\"\nunit = \"Approval\"\n",
            names.name
        );
        let monitoring = crate::parse_toml(&super::super::slice(&text, observer).expect("slice"))
            .expect("reads");
        assert_eq!(monitoring.observed_work_processes, ["Approval"]);
        assert_eq!(
            monitoring.xmip_applications,
            Vec::<crate::ApplicationSection>::new(),
            "no unbound executable section"
        );
        let work =
            crate::parse_toml(&super::super::slice(&text, worker).expect("slice")).expect("reads");
        assert_eq!(work.observed_work_processes, Vec::<String>::new());
    }
}
