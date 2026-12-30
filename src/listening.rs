//! What a node listens on beside its Receive Locations, read from its
//! configuration: the one rule its machine's firewall is opened by
//! (`xmip-service --listening`; ADR-0015, amendment 2026-10-21) and the
//! Firewall & Proxy Report says its crossings by (`xmip-core-firewall`).
//!
//! The operate listener at `[operate] listen`; the Storage listener at
//! `[storage] listen` where the node declares the Storage role, or the
//! witness role, which answers the Storage nodes there; and the cluster's
//! authority, where `[provision.node]` serves it, at its `serve` and
//! `publish` addresses (ADR-0034, amendment 2026-10-22). Until 2026-12-30
//! the two each read this for themselves: the Report had the Storage nodes
//! reach the witness, and its machine's firewall kept them out.

use std::collections::BTreeMap;

use node::NodeRole;
use xcore::settings::Given;

use crate::{LocationSettings, XmipConfigurationDocument};

/// The purpose's table the authority is served by, `[provision.node]`.
pub const NODE: &str = "node";

/// The technology whose table serves the cluster's authority.
pub const AUTHORITY: &str = "xmip-core-provision-internal-ca";

/// One of a node's own listeners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listener {
    /// Those that operate and monitor the node.
    Operate,
    /// Xmip Storage's, on a Storage node and on the witness.
    Storage,
    /// The cluster's authority issuing certificates over ACME.
    Acme,
    /// The cluster's authority publishing its list and certificate.
    Published,
}

impl Listener {
    /// Its words, as `--listening` says it.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Operate => "operate",
            Self::Storage => "storage",
            Self::Acme => "the cluster authority's ACME",
            Self::Published => "the cluster authority's list",
        }
    }
}

/// Each of the node's own listeners whose address names a port, over TCP.
#[must_use]
pub fn listeners(document: &XmipConfigurationDocument) -> Vec<(u16, Listener)> {
    let operate = document.operate.as_ref();
    let operate = operate.and_then(|operate| operate.listen.as_deref());
    let roles = NodeRole::declared(document.roles.as_deref().unwrap_or(""));
    let serves = roles.is_ok_and(|roles| {
        roles.contains(&NodeRole::Storage) || roles.contains(&NodeRole::Witness)
    });
    let storage = document.storage.listen.as_deref().filter(|_| serves);
    let own = [(operate, Listener::Operate), (storage, Listener::Storage)];
    own.into_iter()
        .filter_map(|(address, listener)| Some((port_of(address?)?, listener)))
        .chain(
            authority(&document.provision)
                .into_iter()
                .filter_map(|(address, listener)| Some((port_of(&address)?, listener))),
        )
        .collect()
}

/// The addresses `[provision.node]` of `provision` has the cluster's
/// authority listen at; none where the node does not serve it.
#[must_use]
pub fn authority(provision: &BTreeMap<String, LocationSettings>) -> Vec<(String, Listener)> {
    let Some(table) = provision.get(NODE) else {
        return Vec::new();
    };
    let given = table.given();
    let text = |key: &str| {
        given.iter().find_map(|(name, value)| match value {
            Given::Text(text) if name == key => Some(text.clone()),
            _ => None,
        })
    };
    if text("source").as_deref() != Some(AUTHORITY) {
        return Vec::new();
    }
    [("serve", Listener::Acme), ("publish", Listener::Published)]
        .into_iter()
        .filter_map(|(key, listener)| text(key).map(|address| (address, listener)))
        .collect()
}

/// The port an address names, as `net` reads every address. None for a path
/// or an address with no port.
#[must_use]
pub fn port_of(address: &str) -> Option<u16> {
    let named = if address.contains("://") {
        net::Target::parse(address).and_then(|target| target.host_and_port())
    } else {
        net::authority::parse(address)
    };
    let (_, port) = named.ok()?;
    port.filter(|port| *port > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "[service]\nname = \"n\"\ncluster_name = \"c\"\nnode_name = \"d\"\n";

    #[test]
    fn a_port_is_read_from_every_address_that_names_one() {
        assert_eq!(port_of("0.0.0.0:7401"), Some(7401));
        assert_eq!(port_of("[::]:7401"), Some(7401));
        assert_eq!(port_of("http://0.0.0.0:8080/orders"), Some(8080));
        assert_eq!(port_of("/var/xmip/in"), None);
        assert_eq!(port_of("D:/Xmip/in"), None);
        assert_eq!(port_of("host:0"), None);
    }

    /// The Storage nodes ask the witness which of them writes, so it listens
    /// for them as they do for the others; a node of any other role does not.
    #[test]
    fn a_storage_node_and_a_witness_listen_for_storage_and_no_other() {
        for (role, listens) in [("storage", true), ("witness", true), ("receiving", false)] {
            let file = format!("roles = \"{role}\"\n[storage]\nlisten = \"0.0.0.0:7443\"\n{HEAD}");
            let document = crate::parse_toml(&file).expect("reads");
            let expected = if listens {
                vec![(7443, Listener::Storage)]
            } else {
                Vec::new()
            };
            assert_eq!(listeners(&document), expected, "{role}");
        }
    }

    #[test]
    fn the_clusters_authority_listens_where_its_table_serves_it() {
        let file = format!(
            "[provision.node]\nsource = \"{AUTHORITY}\"\nserve = \"0.0.0.0:7444\"\n\
             publish = \"0.0.0.0:7445\"\n{HEAD}"
        );
        let document = crate::parse_toml(&file).expect("reads");
        assert_eq!(
            listeners(&document),
            [(7444, Listener::Acme), (7445, Listener::Published)]
        );
    }
}
