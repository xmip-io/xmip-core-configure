//! Every node the application's bindings place message-path work on.

use super::ApplicationBinding;
use std::collections::BTreeSet;

/// Nodes bound to Receive Locations, Send Ports or Work Processes, each
/// once. Storage traffic from a processing-only node is just as real as
/// traffic from a node with a Location (ADR-0052, amendment 2026-12-15).
#[must_use]
pub fn bound_nodes(bindings: &[ApplicationBinding]) -> Vec<String> {
    let bound: BTreeSet<&str> = bindings
        .iter()
        .flat_map(|binding| {
            binding
                .receive_locations
                .iter()
                .chain(&binding.send_ports)
                .map(|location| location.node.as_str())
                .chain(
                    binding
                        .work_processes
                        .iter()
                        .map(|process| process.node.as_str()),
                )
        })
        .collect();
    bound.into_iter().map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_processing_only_node_is_bound_and_shared_nodes_are_not_duplicated() {
        let binding: ApplicationBinding = toml::from_str(
            r#"
name = "Orders"
[[receive_locations]]
name = "In"
node = "edge"
address = "/in"
[[send_ports]]
name = "Out"
node = "edge"
address = "/out"
[[work_processes]]
name = "Approval"
node = "processor"
[[work_processes]]
name = "Confirmation"
node = "processor"
"#,
        )
        .expect("bindings read");
        assert_eq!(bound_nodes(&[binding]), ["edge", "processor"]);
    }
}
