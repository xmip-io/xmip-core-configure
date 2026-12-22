//! How many of each part a cluster's file gives, so a part only one of
//! which stands is found before it fails (ADR-0072, amendment 2026-12-09;
//! the Resilience Report, which takes in what *Redundancy* and *Fail Over*
//! were named for): each role and the nodes declaring it, the Storage nodes
//! `[storage] nodes` lists, each piece of work with the nodes able to take
//! it and those it runs on ([`crate::placed::running`]), and each Send
//! Port's Send Locations with its failover. Read from the file alone; what
//! only a running cluster knows — a standby's lag behind its primary — is
//! the publication's. Nothing is read from a node's name.

use node::{Capability, NodeRole};
use toml::Value;

use crate::placed::Placed;
use crate::placed::running::{Runs, runs};
use crate::port::{Failover, Retry};
use crate::{cluster, document, section};

/// What the cluster's file gives of each part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Redundancy {
    /// Each role some node declares, and each stage role its work needs,
    /// with the nodes declaring it, in the order the file names them; all
    /// but the storage role, whose nodes `storage` gives as Xmip Storage
    /// reaches them.
    pub roles: Vec<(NodeRole, Vec<String>)>,
    /// Xmip Storage's nodes.
    pub storage: Storage,
    /// Each piece of work the file designs.
    pub work: Vec<Work>,
    /// Each Send Port, with the Send Locations it leaves by.
    pub sends: Vec<Send>,
}

/// The Storage nodes `[storage] nodes` lists: the first listed the
/// configured primary, the others its standbys (ADR-0056, amendment
/// 2026-10-22).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Storage {
    /// Each entry as written, `host:port`.
    pub listed: Vec<String>,
    /// Independent grant endpoint and set, excluded from the data copies.
    pub witness: Option<crate::storage::WitnessConfiguration>,
    /// Each entry naming a node of the file, with its place in the list.
    pub nodes: Vec<(String, u32)>,
}

impl Storage {
    /// The configured host, before deployment translates it to an address.
    #[must_use]
    pub fn witness_host(&self) -> Option<&str> {
        self.witness
            .as_ref()?
            .address
            .as_str()
            .rsplit_once(':')
            .map(|(host, _)| host)
    }
}

/// One piece of work: a Receive Location, a Send Port or a Work Process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub placed: Placed,
    /// The role serving its stage.
    pub role: NodeRole,
    pub application: String,
    pub name: String,
    /// The Node capabilities it requires beside its stage.
    pub requires: Vec<String>,
    /// Every node able to take it, its stage served and each capability
    /// declared, in the file's order.
    pub able: Vec<String>,
    /// The nodes it runs on: one for a Receive Location or Send Port, each
    /// able node for a Work Process; none where no node takes it.
    pub runs_on: Vec<String>,
}

/// One Send Port and how it fails over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Send {
    pub application: String,
    pub name: String,
    /// The Send Locations it leaves by, in the order tried.
    pub leaves_by: Vec<String>,
    pub failover: Option<Failover>,
    pub retry: Option<Retry>,
}

/// What the cluster's file `cluster` gives of each part.
///
/// # Errors
/// Where the file does not read or slice, or a node's roles or
/// capabilities, its Applications or its `[storage] nodes` do not read.
pub fn of(cluster: &str) -> Result<Redundancy, String> {
    let declared = cluster::capabilities(cluster)?;
    let runs = runs(cluster)?;
    let applications = section::applications(cluster)?;
    let mut work = Vec::new();
    let mut sends = Vec::new();
    for application in &applications {
        let receives = application
            .receive_locations
            .iter()
            .map(|one| (Placed::Receive, &one.name, &one.requires));
        let ports = application
            .send_ports
            .iter()
            .map(|one| (Placed::Send, &one.name, &one.requires));
        let processes = application
            .work_processes
            .iter()
            .map(|one| (Placed::Process, &one.name, &one.requires));
        for (placed, name, requires) in receives.chain(ports).chain(processes) {
            work.push(Work {
                placed,
                role: NodeRole::serving(placed.stage()),
                application: application.name.clone(),
                name: name.clone(),
                requires: requires.clone(),
                able: able(&declared, placed, requires),
                runs_on: on(&runs, placed, &application.name, name),
            });
        }
        sends.extend(application.send_ports.iter().map(|port| Send {
            application: application.name.clone(),
            name: port.name.clone(),
            leaves_by: port.leaves_by().to_vec(),
            failover: port.failover,
            retry: port.retry.clone(),
        }));
    }
    Ok(Redundancy {
        roles: roles(&declared, &work),
        storage: storage(cluster)?,
        work,
        sends,
    })
}

/// Each role but storage some node of `declared` declares, and each stage
/// role `work` needs, in [`NodeRole::ALL`]'s order, with the nodes
/// declaring it.
fn roles(declared: &[(String, Capability)], work: &[Work]) -> Vec<(NodeRole, Vec<String>)> {
    NodeRole::ALL
        .into_iter()
        .filter(|role| *role != NodeRole::Storage)
        .filter_map(|role| {
            let nodes: Vec<String> = declared
                .iter()
                .filter(|(_, capability)| capability.roles().contains(&role))
                .map(|(node, _)| node.clone())
                .collect();
            let needed = work.iter().any(|one| one.role == role);
            (needed || !nodes.is_empty()).then_some((role, nodes))
        })
        .collect()
}

/// Every node of `declared` able to take work of `placed` requiring
/// `requires`: none where a word is no Node capability, which the placement
/// refuses.
fn able(declared: &[(String, Capability)], placed: Placed, requires: &[String]) -> Vec<String> {
    let Ok(requirement) = placed.requirement().requiring(requires) else {
        return Vec::new();
    };
    declared
        .iter()
        .filter(|(_, capability)| capability.satisfies(&requirement))
        .map(|(node, _)| node.clone())
        .collect()
}

/// The nodes `runs` puts the work `name` of `application` on.
fn on(runs: &Runs, placed: Placed, application: &str, name: &str) -> Vec<String> {
    runs.nodes(placed, application, name)
        .into_iter()
        .map(str::to_string)
        .collect()
}

/// The Storage nodes the cluster's file lists.
/// Read only the Storage set and its optional arbitration endpoint.
///
/// # Errors
/// Invalid cluster or witness settings.
pub fn storage(cluster: &str) -> Result<Storage, String> {
    let table = document::read(cluster)?;
    let listed = match table
        .get("storage")
        .and_then(|storage| storage.get(cluster::NODES))
    {
        Some(Value::Array(listed)) => listed
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    };
    let witness = table
        .get("storage")
        .and_then(|value| value.get("witness"))
        .cloned()
        .map(Value::try_into)
        .transpose()
        .map_err(|why| format!("{why}"))?;
    Ok(Storage {
        witness,
        listed,
        nodes: cluster::storage_places(cluster)?,
    })
}

#[cfg(test)]
mod tests;
