//! A cluster's configuration, `cluster.xmip`, and the one slicing of it into
//! each node's (ADR-0031, amendment 2026-10-03: *There is one xmip.toml
//! file per cluster. When deployed the sections regarding a node will be
//! sliced to that node*).
//!
//! What the whole cluster shares is written once, at the top; what concerns
//! one node is under `[nodes.<name>]`, in the same sections a node's own
//! document has:
//!
//! ```toml
//! [service]
//! name = "xmip"
//! cluster_name = "<cluster>"
//!
//! [tuning]
//! segments = 44
//!
//! [nodes.<node>.service]
//! name = "xmip-<node>"
//!
//! [nodes.<node>.tuning]
//! receive_threads_per_hardware_thread = 4
//!
//! [nodes.<another>.runtime]
//! storage = "postgresql"
//! connection = "host=db-1.example dbname=xmip_runtime user=xmip_storage"
//!
//! [nodes.<another>.storage.database]
//! password = "xmip-storage-database"
//! ```
//!
//! The names are the cluster's own, chosen by whoever runs it; `<node>`
//! and `<another>` stand for two.
//!
//! [`slice()`] writes one node its document: the shared sections and the
//! node's own, the node's value winning where both say one. Tables merge
//! key by key; an array of tables that each have a `name` —
//! `[[receive_locations]]`, `[[applications]]` — merges entry by entry on
//! the name, an entry the node names that the cluster does not being added;
//! any other value the node gives replaces the cluster's. `[service]
//! node_name` is the node's key under `[nodes]`, and `[service] nodes`
//! every node the file declares, in its order: both written by the slice
//! and never by hand, the list what the cluster's authority issues node
//! certificates to and Xmip Storage admits nodes by (ADR-0034, amendment
//! 2026-12-06). A Xmip Application held as a section,
//! `[[xmip_applications]]` ([`crate::section`]), is given only to the
//! nodes whose bindings name it. Desired state calls it as each node is deployed
//! (`deployment-model.md` section 8), and the runtime's validation calls it
//! for every node the file declares.

use node::{Capability, NodeRole};
use toml::{Table, Value};

use crate::document::read;
use crate::section::SECTIONS;

mod environment;
mod named;
mod observed;

pub use environment::{environment_file, environment_text};
pub use named::{cluster_name, slice_named};

/// The table a cluster's file declares its nodes in.
pub const NODES: &str = "nodes";

/// Where the cluster runs, which no node is given (ADR-0031, amendment 2026-11-25).
pub const ENVIRONMENT: &str = "environment";

/// The names of the nodes the cluster's file `cluster` declares, in the
/// file's order.
///
/// # Errors
/// When the text is not TOML or `[nodes]` is not a table of tables.
pub fn nodes(cluster: &str) -> Result<Vec<String>, String> {
    let table = read(cluster)?;
    Ok(declared(cluster, &table)?
        .into_iter()
        .map(|(node, _)| node)
        .collect())
}

/// The key a node's table declares its roles under: `node::NodeRole`'s
/// words, by comma or plus (ADR-0056, amendment 2026-10-01).
pub const ROLES: &str = "roles";

/// The key a node's table declares its Node capabilities under: a list of
/// words naming what its environment gives it, a firewall opening or
/// software installed, which work requires
/// (`node::Capability::node_capabilities`; ADR-0056, amendment 2026-11-24).
pub const CAPABILITIES: &str = "capabilities";

/// Each node the cluster's file `cluster` declares, in the file's order,
/// with the roles its [`ROLES`] declares, read by
/// `node::NodeRole::declared` and as one declaration says them — none
/// where it says none.
///
/// # Errors
/// As [`nodes`], and where a node's [`ROLES`] is not a string or names a
/// word that is no role, REFUSED naming the node.
pub fn roles(cluster: &str) -> Result<Vec<(String, Vec<NodeRole>)>, String> {
    let table = read(cluster)?;
    declared(cluster, &table)?
        .into_iter()
        .map(|(node, own)| Ok((node.clone(), declared_roles(&node, &own)?)))
        .collect()
}

/// Each node the cluster's file `cluster` declares, in the file's order,
/// with what it declares (ADR-0056 clause 1): its [`roles`] and its Node
/// capabilities, its own [`CAPABILITIES`] — `online` among them where it has
/// the internet, and offline where it declares none (ADR-0045; amendment
/// 2026-11-24). What a cluster's work is placed by (`crate::placed`).
///
/// # Errors
/// As [`roles`], and where a node's [`CAPABILITIES`] is no list of words,
/// REFUSED naming the node.
pub fn capabilities(cluster: &str) -> Result<Vec<(String, Capability)>, String> {
    let table = read(cluster)?;
    declared(cluster, &table)?
        .into_iter()
        .map(|(node, own)| {
            let roles = declared_roles(&node, &own)?;
            let words = match own.get(CAPABILITIES) {
                None => Vec::new(),
                Some(Value::Array(words)) if words.iter().all(Value::is_str) => words
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect(),
                Some(_) => return Err(format!("[nodes.{node}] {CAPABILITIES} is a list of words")),
            };
            let declared = Capability::of(&roles)
                .with_declared(&words)
                .map_err(|refused| format!("[nodes.{node}] {CAPABILITIES}: {refused}"))?;
            Ok((node, declared))
        })
        .collect()
}

/// The roles the table `own` of the node `node` declares under [`ROLES`].
fn declared_roles(node: &str, own: &Table) -> Result<Vec<NodeRole>, String> {
    match own.get(ROLES) {
        None => Ok(Vec::new()),
        Some(Value::String(said)) => {
            NodeRole::declared(said).map_err(|refused| format!("[nodes.{node}] {ROLES}: {refused}"))
        }
        Some(_) => Err(format!("[nodes.{node}] {ROLES} is a string of role words")),
    }
}

/// Each node of the cluster's file `cluster` that `[storage] nodes` lists,
/// with its place in that list from zero, in the order listed: the first
/// listed is the configured primary (ADR-0056, amendment 2026-10-22). An
/// entry names a node as every name resolves, its `host` of `host:port`
/// being the node's key under `[nodes]` (`DS1:7443` is the node DS1); an
/// entry naming no node the file declares — a machine's address — places
/// none. What a cluster's drawing relates and stands its Storage nodes by
/// (ADR-0052 and ADR-0056, amendments 2026-11-13).
///
/// # Errors
/// As [`nodes`], and where `[storage] nodes` is not a list of strings.
pub fn storage_places(cluster: &str) -> Result<Vec<(String, u32)>, String> {
    let table = read(cluster)?;
    let declared = declared(cluster, &table)?;
    let listed = match table.get("storage").and_then(|storage| storage.get(NODES)) {
        None => return Ok(Vec::new()),
        Some(Value::Array(listed)) => listed,
        Some(_) => return Err("[storage] nodes is a list of host:port".to_string()),
    };
    let mut places = Vec::new();
    for (place, entry) in listed.iter().enumerate() {
        let Value::String(address) = entry else {
            return Err("[storage] nodes is a list of host:port".to_string());
        };
        let host = address
            .rsplit_once(':')
            .map_or(address.as_str(), |(host, _)| host);
        if declared.iter().any(|(node, _)| node == host) {
            let place = u32::try_from(place).unwrap_or(u32::MAX);
            places.push((host.to_string(), place));
        }
    }
    Ok(places)
}

/// Whether `source` is a cluster's file: it declares its nodes.
#[must_use]
pub fn is_cluster(source: &str) -> bool {
    read(source).is_ok_and(|table| table.contains_key(NODES))
}

/// The node `node`'s configuration document, sliced from the cluster's
/// file `cluster`: what [`crate::parse_toml`] reads. Every node the file
/// declares is listed in its `[service] nodes`, in the file's order, and
/// every one with the monitoring role among its `[operate] observers`
/// (`crate::observers`, ADR-0009, amendment 2026-11-13). Where the file
/// names its cluster ([`cluster_name`]), sliced as that cluster
/// ([`slice_named`]).
///
/// # Errors
/// When the text is not TOML, the cluster declares no node `node`, the
/// cluster's `[service]` names a `node_name`, the node's own names another
/// than its key, or either lists `nodes`.
pub fn slice(cluster: &str, node: &str) -> Result<String, String> {
    match cluster_name(cluster)? {
        Some(name) => slice_named(cluster, node, &name),
        None => sliced(cluster, node),
    }
}

/// [`slice`], the cluster's `[service]` as the file writes it.
fn sliced(cluster: &str, node: &str) -> Result<String, String> {
    let mut table = read(cluster)?;
    let declared = declared(cluster, &table)?;
    let gathering = crate::observers::gathering(&declared);
    let Some((_, own)) = declared.iter().find(|(name, _)| name == node) else {
        // Said in the file's own tables, as every problem this crate finds
        // in a document is: no node is located yet.
        let tables: Vec<String> = declared
            .iter()
            .map(|(name, _)| format!("[nodes.{name}]"))
            .collect();
        return Err(format!(
            "cluster.xmip has no [nodes.{node}]; it has {}",
            if tables.is_empty() {
                "none".to_owned()
            } else {
                tables.join(", ")
            }
        ));
    };
    let mut own = own.clone();
    own.remove(crate::execution::PRIORITY);
    let priorities = crate::execution::priorities(&declared)?;
    table.remove(NODES);
    if let Some(named) = node_name(&table) {
        return Err(format!(
            "the cluster's [service] names the node_name '{named}'; a node's name is its key \
             under [nodes]"
        ));
    }
    if let Some(named) = node_name(&own).filter(|named| *named != node) {
        return Err(format!(
            "[nodes.{node}.service] names the node_name '{named}'; a node's name is its key \
             under [nodes], '{node}'"
        ));
    }
    if [&table, &own].into_iter().any(lists_nodes) {
        return Err(
            "a [service] of cluster.xmip lists nodes; every node's slice lists the cluster's \
             nodes, its [nodes], and none is listed by hand"
                .to_string(),
        );
    }
    if let Some(Value::Table(service)) = own.get_mut("service") {
        service.remove("node_name");
    }
    merge(&mut table, own);
    // The witness arbitrates locally and never joins the replication set.
    if table
        .get("roles")
        .and_then(Value::as_str)
        .is_some_and(|roles| {
            NodeRole::declared(roles).is_ok_and(|list| list == [NodeRole::Witness])
        })
        && let Some(storage) = table.get_mut("storage").and_then(Value::as_table_mut)
    {
        storage.remove("database");
        storage.remove("nodes");
        storage.remove("witness");
        for domain in ["runtime", "administration", "audit"] {
            table.remove(domain);
        }
    }
    if table.contains_key("execution_priorities") {
        return Err("Set execution_priority on each node, not execution_priorities".into());
    }
    if !priorities.is_empty() {
        table.insert(
            "execution_priorities".into(),
            Value::try_from(priorities).map_err(|e| e.to_string())?,
        );
    }
    table.remove(ENVIRONMENT);
    observed::insert(&mut table);
    bound_sections(&mut table);
    crate::observers::listed(&mut table, "observers", &gathering)?;
    if let Some(operate) = table.get_mut("operate").and_then(Value::as_table_mut) {
        operate.remove("monitoring");
        if !gathering.is_empty() {
            let peers = gathering.into_iter().map(Value::String).collect();
            operate.insert("monitoring".into(), Value::Array(peers));
        }
    }
    match table
        .entry("service")
        .or_insert_with(|| Value::Table(Table::new()))
    {
        Value::Table(service) => {
            service.insert("node_name".to_string(), Value::String(node.to_string()));
            let every = declared
                .iter()
                .map(|(name, _)| Value::String(name.clone()))
                .collect();
            service.insert(NODES.to_string(), Value::Array(every));
        }
        _ => return Err("[service] is not a table".to_string()),
    }
    let written = toml::to_string(&table).map_err(|error| error.to_string())?;
    Ok(format!(
        "# The node {node}'s configuration, sliced from its cluster's cluster.xmip.\n\
         # Edit the cluster's file; this one is written again as the node is deployed.\n\n\
         {written}"
    ))
}

/// Every node's document the cluster's file declares, by name: what a
/// surface validates a cluster's file by, one node at a time.
///
/// # Errors
/// As [`slice()`], for the first node that does not slice.
pub fn slices(cluster: &str) -> Result<Vec<(String, String)>, String> {
    nodes(cluster)?
        .into_iter()
        .map(|node| slice(cluster, &node).map(|document| (node, document)))
        .collect()
}

/// Each node `table`, the cluster's file `text` read, declares under
/// [`NODES`], with its own table, in the order the file first names each
/// (`document::keys`; open problem 104): the table keeps its keys in its
/// names' order, which nothing here may go by.
pub(crate) fn declared(text: &str, table: &Table) -> Result<Vec<(String, Table)>, String> {
    let nodes = match table.get(NODES) {
        None => return Ok(Vec::new()),
        Some(Value::Table(nodes)) if nodes.values().all(Value::is_table) => nodes,
        Some(_) => return Err("[nodes] holds one table per node, [nodes.<name>]".to_string()),
    };
    Ok(crate::document::keys(text, &[NODES])?
        .into_iter()
        .filter_map(|node| {
            let own = nodes.get(&node).and_then(Value::as_table)?.clone();
            Some((node, own))
        })
        .collect())
}

/// A node is given the Xmip Applications its bindings name and no other
/// (ADR-0064, amendment 2026-10-03: the sections are sliced to the nodes
/// that bind them).
fn bound_sections(table: &mut Table) {
    let bound: Vec<String> = match table.get("applications") {
        Some(Value::Array(bindings)) => bindings
            .iter()
            .filter_map(|binding| name(binding).map(str::to_string))
            .collect(),
        _ => Vec::new(),
    };
    let emptied = match table.get_mut(SECTIONS) {
        Some(Value::Array(sections)) => {
            sections.retain(|section| name(section).is_some_and(|n| bound.iter().any(|b| b == n)));
            sections.is_empty()
        }
        _ => false,
    };
    if emptied {
        table.remove(SECTIONS);
    }
}

fn node_name(table: &Table) -> Option<&str> {
    table.get("service")?.get("node_name")?.as_str()
}

/// Whether `table`'s `[service]` lists `nodes`, which the slice alone
/// writes.
fn lists_nodes(table: &Table) -> bool {
    table
        .get("service")
        .and_then(|service| service.get(NODES))
        .is_some()
}

/// `over` written onto `base`, `over`'s value winning.
fn merge(base: &mut Table, over: Table) {
    for (key, value) in over {
        match (base.get_mut(&key), value) {
            (Some(Value::Table(shared)), Value::Table(own)) => merge(shared, own),
            (Some(Value::Array(shared)), Value::Array(own)) if named(shared) && named(&own) => {
                for entry in own {
                    let found = shared.iter_mut().find(|held| name(held) == name(&entry));
                    match (found, entry) {
                        (Some(Value::Table(held)), Value::Table(entry)) => merge(held, entry),
                        (_, entry) => shared.push(entry),
                    }
                }
            }
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

fn name(entry: &Value) -> Option<&str> {
    entry.get("name")?.as_str()
}

/// An array of tables each with a `name`: merged entry by entry.
fn named(array: &[Value]) -> bool {
    array
        .iter()
        .all(|entry| entry.is_table() && name(entry).is_some())
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::fixture::{TestCluster, test_cluster};
    use crate::section::ApplicationSection;
    use crate::storage::StorageAddress;

    #[test]
    fn a_witness_has_its_own_listener_and_never_joins_the_pair() {
        let cluster = test_cluster();
        let name = &cluster.with_role("witness").name;
        let text = slice(&cluster.text, name).expect("witness slice");
        let own = crate::parse_toml(&text).expect("witness").storage;
        assert!(own.listen.is_some() && own.nodes.is_empty() && own.witness.is_none());
        for (peer, _) in storage_places(&cluster.text).expect("peers") {
            let text = slice(&cluster.text, &peer).expect("peer slice");
            let pair = crate::parse_toml(&text).expect("storage").storage;
            assert_eq!(pair.nodes.len(), 2);
            assert!(
                pair.witness
                    .expect("authority")
                    .address
                    .as_str()
                    .starts_with(name)
            );
        }
    }

    /// The cluster under test, written from the test cluster's names: the
    /// first node gives its own service name, tuning and Locations, the
    /// second nothing, the third its Storage nodes.
    struct Written {
        text: String,
        cluster: String,
        first: String,
        second: String,
        third: String,
    }

    fn written(cluster: &TestCluster) -> Written {
        let (first, second, third) = (
            cluster.node(0).name.clone(),
            cluster.node(1).name.clone(),
            cluster.node(2).name.clone(),
        );
        let name = &cluster.name;
        let text = format!(
            r#"
[service]
name = "xmip"
cluster_name = "{name}"

[tuning]
segments = 44
receive_idle = "1m"

[[receive_locations]]
name = "drop"
start = true
address = "/var/xmip/in"

[nodes.{first}.service]
name = "xmip-{first}"

[nodes.{first}.tuning]
receive_idle = "30s"

[[nodes.{first}.receive_locations]]
name = "drop"
address = "/srv/{first}/in"

[[nodes.{first}.receive_locations]]
name = "api"
start = true
address = "https://{first}.example/in"

[nodes.{second}]

[nodes.{third}.storage]
nodes = ["{third}.example:7443"]
"#
        );
        Written {
            text,
            cluster: name.clone(),
            first,
            second,
            third,
        }
    }

    fn document(written: &Written, node: &str) -> crate::XmipConfigurationDocument {
        crate::parse_toml(&slice(&written.text, node).expect("slices")).expect("reads")
    }

    #[test]
    fn a_node_reads_the_shared_sections_and_its_own_its_own_winning() {
        let written = written(&test_cluster());
        let first = document(&written, &written.first);
        assert_eq!(first.service.name, format!("xmip-{}", written.first));
        assert_eq!(first.service.cluster_name, written.cluster);
        assert_eq!(first.service.node_name, written.first);
        assert_eq!(first.tuning.0["segments"].as_integer(), Some(44));
        assert_eq!(first.tuning.0["receive_idle"].as_str(), Some("30s"));
        let names: Vec<_> = first.receive_locations.iter().map(|l| &l.name).collect();
        assert_eq!(names, ["drop", "api"]);
        assert_eq!(
            first.receive_locations[0].address,
            format!("/srv/{}/in", written.first)
        );
        assert_eq!(first.receive_locations[0].scheme(), "file");
    }

    /// The Storage nodes `[storage] nodes` lists by name, each at its place
    /// in the list; an address naming no node of the file places none.
    #[test]
    fn the_storage_nodes_listed_by_name_take_their_places_in_the_list() {
        let cluster = test_cluster();
        let [first, second] = [0, 1].map(|at| cluster.node(at).name.clone());
        let text = format!(
            "[storage]\nnodes = [\"{second}:7443\", \"elsewhere.example:7443\", \"{first}:7443\"]\n\
             [nodes.{first}]\nroles = \"storage\"\n[nodes.{second}]\nroles = \"storage\"\n"
        );
        assert_eq!(storage_places(&text), Ok(vec![(second, 0), (first, 2)]));
        assert_eq!(storage_places("[nodes]\n"), Ok(Vec::new()));
        assert_matches!(storage_places("[storage]\nnodes = 7\n"), Err(_));
    }

    #[test]
    fn a_node_with_nothing_of_its_own_reads_the_shared_sections() {
        let written = written(&test_cluster());
        let second = document(&written, &written.second);
        assert_eq!(second.service.name, "xmip");
        assert_eq!(second.service.node_name, written.second);
        assert_eq!(second.receive_locations[0].address, "/var/xmip/in");
        assert_eq!(second.storage.nodes, [] as [StorageAddress; 0]);
        assert_eq!(
            document(&written, &written.third).storage.nodes[0].as_str(),
            format!("{}.example:7443", written.third)
        );
    }

    #[test]
    fn the_nodes_are_named_in_the_file_s_order_and_each_slices() {
        let cluster = test_cluster();
        let written = written(&cluster);
        let expected = [
            written.first.clone(),
            written.second.clone(),
            written.third.clone(),
        ];
        assert_eq!(nodes(&written.text).expect("reads"), expected);
        assert_eq!(slices(&written.text).expect("slices").len(), 3);
        assert!(is_cluster(&written.text));
        assert!(is_cluster(&cluster.text));
        assert!(!is_cluster("[service]\nname = \"n\"\n"));
    }

    #[test]
    fn a_node_the_cluster_does_not_declare_is_refused_naming_those_it_does() {
        let cluster = test_cluster();
        let absent = cluster.absent();
        let refused = slice(&cluster.text, &absent).expect_err("refused");
        assert!(
            refused.contains(&format!("no [nodes.{absent}]")),
            "{refused}"
        );
        for node in &cluster.nodes {
            assert!(
                refused.contains(&format!("[nodes.{}]", node.name)),
                "{refused}"
            );
        }
    }

    #[test]
    fn a_node_name_written_by_hand_is_refused_where_it_disagrees() {
        let cluster = test_cluster();
        let (node, other) = (&cluster.node(0).name, &cluster.node(1).name);
        let shared = format!("[service]\nnode_name = \"{node}\"\n[nodes.{node}]\n");
        assert!(
            slice(&shared, node)
                .expect_err("refused")
                .contains("node_name")
        );
        let disagrees = format!("[nodes.{node}.service]\nnode_name = \"{other}\"\n");
        assert!(
            slice(&disagrees, node)
                .expect_err("refused")
                .contains(&format!("'{other}'"))
        );
        let same = format!(
            "[service]\nname = \"n\"\ncluster_name = \"{}\"\n\
             [nodes.{node}.service]\nnode_name = \"{node}\"\n",
            cluster.name
        );
        assert_matches!(slice(&same, node), Ok(_));
    }

    /// Every node's slice lists every node the file declares, in its order:
    /// what the cluster's authority issues node certificates to and Xmip
    /// Storage admits nodes by (ADR-0034, amendment 2026-12-06).
    #[test]
    fn every_slice_lists_every_node_the_file_declares_in_its_order() {
        let written = written(&test_cluster());
        let every = [
            written.first.clone(),
            written.second.clone(),
            written.third.clone(),
        ];
        for node in &every {
            let document = document(&written, node);
            assert_eq!(document.service.nodes, every, "{node}'s slice");
            assert_eq!(document.service.cluster_nodes(), every);
        }
    }

    /// The list is the slice's, from `[nodes]`, and a `[service]` of the
    /// cluster's file listing one, shared or a node's own, is refused.
    #[test]
    fn a_list_of_nodes_written_by_hand_is_refused() {
        let cluster = test_cluster();
        let (node, other) = (&cluster.node(0).name, &cluster.node(1).name);
        let shared = format!("[service]\nnodes = [\"{other}\"]\n[nodes.{node}]\n");
        let own = format!("[nodes.{node}.service]\nnodes = [\"{other}\"]\n");
        for text in [shared, own] {
            let refused = slice(&text, node).expect_err("refused");
            assert!(refused.contains("lists nodes"), "{refused}");
        }
    }

    #[test]
    fn an_application_section_is_sliced_to_the_nodes_that_bind_it() {
        let cluster = test_cluster();
        let (first, second) = (&cluster.node(0).name, &cluster.node(1).name);
        let text = format!(
            "[service]\nname = \"xmip\"\ncluster_name = \"{}\"\n\n\
             [[xmip_applications]]\nname = \"Orders\"\n\n\
             [[xmip_applications.send_ports]]\nname = \"Billing\"\n\n\
             [[xmip_applications]]\nname = \"Spare\"\n\n\
             [[nodes.{first}.applications]]\nname = \"Orders\"\n\n[nodes.{second}]\n",
            cluster.name
        );
        let binding = crate::parse_toml(&slice(&text, first).expect("slices")).expect("reads");
        let names: Vec<_> = binding
            .xmip_applications
            .iter()
            .map(ApplicationSection::name)
            .collect();
        assert_eq!(names, ["Orders"]);
        assert_eq!(crate::binding_problems(&binding), [] as [String; 0]);

        let bare = crate::parse_toml(&slice(&text, second).expect("slices")).expect("reads");
        assert_eq!(bare.xmip_applications, [] as [ApplicationSection; 0]);
    }

    #[test]
    fn a_slice_is_no_cluster_and_nodes_not_tables_are_refused() {
        let cluster = test_cluster();
        let node = &cluster.node(0).name;
        assert!(!is_cluster(&slice(&cluster.text, node).expect("slices")));
        assert_matches!(nodes(&format!("nodes = [\"{node}\"]\n")), Err(_));
        assert_matches!(nodes(&format!("[nodes]\n{node} = 1\n")), Err(_));
    }

    #[test]
    fn each_node_declares_the_roles_its_roles_says_and_none_where_it_says_none() {
        let cluster = test_cluster();
        let [one, two] = [0, 1].map(|place| cluster.node(place).name.clone());
        let text =
            format!("[nodes.{one}]\n{ROLES} = \"sending, work-processing\"\n\n[nodes.{two}]\n");
        let expected = vec![
            (
                one.clone(),
                vec![NodeRole::WorkProcessing, NodeRole::Sending],
            ),
            (two, Vec::new()),
        ];
        assert_eq!(roles(&text).expect("reads"), expected);
        let plus = format!("[nodes.{one}]\n{ROLES} = \"receiving+sending\"\n");
        assert_eq!(
            roles(&plus).expect("reads")[0].1,
            [NodeRole::Receiving, NodeRole::Sending]
        );
        let three = format!("[nodes.{one}]\n{ROLES} = \"sending,work-processing,receiving\"\n");
        assert_eq!(
            roles(&three).expect("reads")[0].1,
            [
                NodeRole::Receiving,
                NodeRole::WorkProcessing,
                NodeRole::Sending
            ]
        );
        assert_matches!(roles(&format!("[nodes.{one}]\n{ROLES} = 1\n")), Err(_));
        let stranger = roles(&format!("[nodes.{one}]\n{ROLES} = \"receiving,relay\"\n"))
            .expect_err("relay is no role");
        assert!(
            stranger.starts_with(&format!(
                "[nodes.{one}] {ROLES}: REFUSED: no role is called relay"
            )),
            "{stranger}"
        );
        let declared = roles(&cluster.text).expect("the test cluster reads");
        assert_eq!(declared.len(), cluster.nodes.len());
    }

    /// Online is a Node capability a node declares as any other, and one
    /// that declares none is offline (ADR-0045; ADR-0056, amendment
    /// 2026-11-24).
    #[test]
    fn a_node_declares_online_as_a_node_capability_and_none_is_offline() {
        let cluster = test_cluster();
        let [one, two] = [0, 1].map(|place| cluster.node(place).name.clone());
        let text = format!(
            "[nodes.{one}]\n{ROLES} = \"receiving\"\n{CAPABILITIES} = [\"{}\"]\n\
             [nodes.{two}]\n",
            node::ONLINE
        );
        let declared = capabilities(&text).expect("reads");
        let online = [node::ONLINE.to_string()];
        assert_eq!(
            declared[0].1,
            Capability::of(&[NodeRole::Receiving])
                .with_declared(&online)
                .expect("a word")
        );
        assert!(declared[0].1.satisfies(&node::Requirement::online()));
        assert!(
            !declared[1].1.satisfies(&node::Requirement::online()),
            "offline"
        );
        let sliced = slice_named(&text, &one, &cluster.name).expect("slices");
        let sliced = crate::parse_toml(&sliced).expect("reads");
        assert_eq!(sliced.capabilities, online, "as its slice reads it");
    }

    /// The nodes come in the order the file first names each, never in
    /// their names' order (open problem 104): renaming a node moves nothing
    /// a placement goes round.
    #[test]
    fn the_nodes_come_in_the_file_s_order_and_never_their_names_order() {
        let cluster = test_cluster();
        let [one, two, three] = [0, 1, 2].map(|place| cluster.node(place).name.clone());
        let text = format!(
            "[nodes.{three}]\n{ROLES} = \"sending\"\n[nodes.{one}]\n\
             [nodes.{two}.service]\nname = \"xmip-{two}\"\n[nodes.{one}.tuning]\nsegments = 4\n"
        );
        let order = [three, one, two];
        let mut names = order.clone();
        names.sort();
        assert_ne!(order, names, "the file's order is not its names' order");
        assert_eq!(nodes(&text).expect("reads"), order);
        let read: Vec<String> = roles(&text)
            .expect("reads")
            .into_iter()
            .map(|(node, _)| node)
            .collect();
        assert_eq!(read, order);
        let declared: Vec<String> = capabilities(&text)
            .expect("reads")
            .into_iter()
            .map(|(node, _)| node)
            .collect();
        assert_eq!(declared, order);
    }

    /// A node declares its Node capabilities in its own table, a list of
    /// words, and anything else there is refused naming the node.
    #[test]
    fn a_node_declares_its_node_capabilities_as_words() {
        let cluster = test_cluster();
        let [one, two] = [0, 1].map(|place| cluster.node(place).name.clone());
        let text = format!(
            "[nodes.{one}]\n{ROLES} = \"work-processing\"\n\
             {CAPABILITIES} = [\"order-approval-module\", \"erp-direct\"]\n[nodes.{two}]\n"
        );
        let declared = capabilities(&text).expect("reads");
        assert_eq!(
            declared[0].1.declared(),
            ["order-approval-module", "erp-direct"]
        );
        assert_eq!(declared[1].1.declared(), [] as [String; 0]);
        let upper = text.replace("erp-direct", "ERP");
        let refused = capabilities(&upper).expect_err("no word");
        assert!(
            refused.starts_with(&format!(
                "[nodes.{one}] {CAPABILITIES}: REFUSED: 'ERP' is no Node capability"
            )),
            "{refused}"
        );
        let string = format!("[nodes.{one}]\n{CAPABILITIES} = \"erp-direct\"\n");
        assert_eq!(
            capabilities(&string),
            Err(format!("[nodes.{one}] {CAPABILITIES} is a list of words"))
        );
        let sliced = slice_named(&text, &one, &cluster.name).expect("slices");
        let sliced = crate::parse_toml(&sliced).expect("reads");
        assert_eq!(sliced.capabilities, ["order-approval-module", "erp-direct"]);
    }

    /// Where the cluster runs is the environment's: no node's slice holds
    /// it, the cluster's table or one a node's own section gives.
    #[test]
    fn the_environment_is_given_to_no_node() {
        let cluster = test_cluster();
        let node = &cluster.node(0).name;
        let text = format!(
            "[environment]\ndomain = \"example.test\"\n\
             [environment.far_ends]\nsenders = [\"a\"]\n\
             [nodes.{node}]\n{ROLES} = \"receiving\"\n\
             [nodes.{node}.environment.machine]\ncpu = 1\n"
        );
        let sliced = slice_named(&text, node, &cluster.name).expect("slices");
        let table: Table = sliced.parse().expect("a slice is TOML");
        assert!(!table.contains_key(ENVIRONMENT), "{sliced}");
        assert_matches!(crate::parse_toml(&sliced), Ok(_), "{sliced}");
    }
}
