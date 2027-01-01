//! A node's configuration document, sliced from its cluster's file: the
//! cluster's tables with the node's own written over them.

use node::NodeRole;
use toml::{Table, Value};

use super::named::name_in;
use super::{ENVIRONMENT, NODES, declared, observed};
use crate::document::read;
use crate::section::SECTIONS;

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
/// than its key, either lists `nodes`, two `[[xmip_applications]]` are of
/// one name, or a Correlation's key reads a context property of a Xmip Journey
/// no Subscription declares.
pub fn slice(cluster: &str, node: &str) -> Result<String, String> {
    Cluster::read(cluster)?.under_its_name()?.cut(node)
}

/// A cluster's file read once, for every node a slice is cut for.
pub(super) struct Cluster {
    table: Table,
    declared: Vec<(String, Table)>,
    /// The cluster's name, where it is known.
    name: Option<String>,
}

impl Cluster {
    /// # Errors
    /// The text is not TOML, or `[nodes]` is not a table of tables.
    pub(super) fn read(text: &str) -> Result<Self, String> {
        let table = read(text)?;
        let declared = declared(text, &table)?;
        Ok(Self {
            table,
            declared,
            name: None,
        })
    }

    /// As the cluster the file names, where it names one.
    fn under_its_name(self) -> Result<Self, String> {
        match name_in(&self.table)? {
            Some(name) => self.named(&name),
            None => Ok(self),
        }
    }

    /// As the cluster `name`, which a file naming another refuses.
    pub(super) fn named(mut self, name: &str) -> Result<Self, String> {
        if name.trim().is_empty() {
            return Err("the environment names no cluster for cluster.xmip".to_string());
        }
        if let Some(declared) = name_in(&self.table)?.filter(|declared| declared != name) {
            return Err(format!(
                "cluster.xmip names the cluster '{declared}', and its environment names '{name}'"
            ));
        }
        self.name = Some(name.to_string());
        Ok(self)
    }

    /// The document of `node`.
    pub(super) fn cut(&self, node: &str) -> Result<String, String> {
        let mut table = self.table.clone();
        if let Some(name) = &self.name {
            name_service(&mut table, name, node)?;
        }
        let declared = &self.declared;
        let gathering = crate::observers::gathering(declared);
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
        // Said of the cluster's whole file: a slice keeps only what its node binds.
        if let Some(Value::Array(sections)) = table.get(SECTIONS) {
            let twice = crate::section::repeated(sections.iter().filter_map(name));
            if !twice.is_empty() {
                return Err(twice.join("\n"));
            }
        }
        let undeclared = crate::correlation::undeclared(&table);
        if !undeclared.is_empty() {
            return Err(undeclared.join("\n"));
        }
        let mut own = own.clone();
        own.remove(crate::execution::PRIORITY);
        let priorities = crate::execution::priorities(declared)?;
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
}

/// Give the slice of `node` the cluster's name, and its service one where
/// nothing names it.
fn name_service(table: &mut Table, name: &str, node: &str) -> Result<(), String> {
    let Value::Table(service) = table
        .entry("service")
        .or_insert_with(|| Value::Table(Table::new()))
    else {
        return Err("[service] is not a table".to_string());
    };
    service
        .entry("cluster_name")
        .or_insert_with(|| Value::String(name.to_string()));
    service
        .entry("name")
        .or_insert_with(|| Value::String(format!("xmip-{node}")));
    Ok(())
}

/// Every node's document the cluster's file declares, by name: what a
/// surface validates a cluster's file by, one node at a time.
///
/// # Errors
/// As [`slice()`], for the first node that does not slice.
pub fn slices(cluster: &str) -> Result<Vec<(String, String)>, String> {
    let cluster = Cluster::read(cluster)?.under_its_name()?;
    let cut = |(node, _): &(String, Table)| Ok((node.clone(), cluster.cut(node)?));
    cluster.declared.iter().map(cut).collect()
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
