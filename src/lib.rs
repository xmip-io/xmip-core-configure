//! The node configuration document, and the one reading of it.
//!
//! `XmipConfigurationDocument` is the one model of a node's configuration
//! in the estate. The runtime builds its execution tree from it, and the
//! desktop editor validates what it writes through the runtime's
//! `xmip_validate_v1` (ADR-0027, amendment 2026-09-05), which reads it here.
//! Until 2026-09-24 a second tree, `XmipServiceConfiguration`, restated every
//! field under other names and the runtime read that one; it is gone
//! (open problem 25, row b).
//!
//! What the runtime requires, the document requires: a Location's
//! `address` has no default, so a document without it is refused, not
//! completed. The scheme it is entered with chooses its transport
//! ([`ConfiguredLocation::scheme`]). A Location starts unless its `start`
//! says `false`, when it is known and not started ([`NOT_STARTED`]).
//!
//! A Xmip Application (ADR-0064) — an integration as a developer designs
//! it: its Receive Ports and Locations, Subscriptions, Work Processes and
//! Send Ports, with no environment in it but the capabilities its work
//! requires of a node's — is a section of the cluster's one `cluster.xmip`,
//! `[[xmip_applications]]` ([`section`]), read by [`parse_application`]. A
//! node's configuration *binds* the sections it runs (`[[applications]]`,
//! [`binding`]) and [`bind`] joins the two into what one node runs; where an
//! environment writes no binding by hand, [`placed`] places each Location on
//! the nodes declaring what it requires. The designer's view of these
//! documents and the edits it makes are `xmip-core-operate`'s `design`,
//! which reads them through this crate (ADR-0064, amendment 2026-11-16).

pub mod application;
pub mod binding;
pub mod cluster;
pub mod connection;
pub mod contact;
pub mod correlation;
pub mod database;
pub mod dependency;
pub mod directory;
pub mod document;
pub mod encoding;
pub mod entry;
pub mod execution;
pub mod external_peer;
#[cfg(any(test, feature = "test-support"))]
#[expect(clippy::panic, reason = "a fixture fails the test it cannot serve")]
pub mod fixture;
pub mod listening;
pub mod modules;
pub mod observers;
pub mod operate;
pub mod party;
pub mod placed;
pub mod port;
pub mod presenting;
pub mod proxy;
pub mod redundancy;
pub mod residence;
pub mod retention;
pub mod section;
pub mod service;
pub mod settings;
pub mod signed;
mod source_party;
pub mod standard;
pub mod start;
pub mod step;
pub mod storage;
pub mod store;
pub mod work_process;

pub use application::{SendPortGroup, XmipApplication, parse_application};
pub use binding::{
    ApplicationBinding, Bound, BoundLocation, BoundReceivePort, BoundWorkProcess, bind,
    binding_problems,
};
pub use cluster::{is_cluster, slice, slice_named, slices};
pub use correlation::Correlation;
pub use database::DomainConfiguration;
pub use document::{DocumentKind, document_kind};
pub use entry::subscription_entry;
pub use external_peer::ExternalPeer;
pub use modules::ModuleConfiguration;
pub use operate::OperateConfiguration;
pub use party::{PartyConfiguration, PartyIdentity};
pub use port::{
    Depth, DesignedReceiveLocation, DesignedReceivePort, DesignedSendPort, DesignedWorkProcess,
    Failover, OnFailure, Retry, takes_large,
};
pub use proxy::{ProxyConfiguration, TrustedProxyConfiguration};
pub use retention::RetentionConfiguration;
pub use section::{ApplicationSection, applications};
pub use service::{DEFAULT_DATA, ServiceConfiguration, ShortName};
pub use settings::{Declarations, LocationSettings, location_problems};
pub use step::{Attached, StepEntry};
pub use storage::{Presented, StorageConfiguration};
pub use store::StoreConfiguration;
pub use work_process::WorkProcessConfiguration;

use std::collections::BTreeMap;

mod accept;
pub use accept::Accept;
mod receive_limits;
pub use receive_limits::ReceiveLimits;
use serde::{Deserialize, Serialize};

/// The words every problem opens with that is the TOML reader's: a surface
/// shows it whole, because its message spans lines.
pub const PARSE_FAILED: &str = "configuration parse failed";

/// What every surface shows for a Receive Location, Send Port or Send
/// Location whose `start` says `false`: it is known and not started (the
/// owner, 2026-10-13; ADR-0064, amendment 2026-10-28).
pub const NOT_STARTED: &str = "not started: the configuration says false";

/// A Location's `start` where it says none: a Location entered by its
/// address starts, a bound Send Port as a Location (ADR-0064, amendment
/// 2026-10-28).
const fn starts() -> bool {
    true
}

/// One node's configuration, as the TOML on disk says it (ADR-0031). A
/// table or key it does not know is refused, naming it, never passed over;
/// what a cluster's file has besides — [`cluster::NODES`],
/// [`cluster::ENVIRONMENT`] — its slicing takes out ([`slice()`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct XmipConfigurationDocument {
    /// Generated from the selected cluster's node tables when slicing.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub execution_priorities: BTreeMap<String, u32>,
    /// The roles the node declares, as its cluster's `[nodes.<name>]`
    /// [`cluster::ROLES`] writes them and the slice gives them: role words
    /// by comma or plus, whose parse is `node::NodeRole`'s. Absent, it
    /// declares none. Only a node declaring `storage` keeps Xmip Storage
    /// itself (ADR-0056, amendment 2026-10-20).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roles: Option<String>,
    /// The node's Node capabilities, as its cluster's `[nodes.<name>]`
    /// [`cluster::CAPABILITIES`] writes them and the slice gives them: words
    /// naming what its environment gives it, which work placed on it may
    /// require, matched and never read (ADR-0056, amendment 2026-11-24).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<String>,
    /// Definition names this node observes through Storage, derived from the
    /// cluster before executable Application sections are sliced away.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observed_work_processes: Vec<String>,
    pub service: ServiceConfiguration,
    // All four collections default to empty. A node with modules and no
    // processes is legitimate, and so is one an editor has only half built —
    // and a missing array should read as a validation problem an operator can
    // act on, not a "parse error at line 1" that points at nothing. Added
    // 2026-09-05, when the desktop editor needed to validate documents in
    // progress.
    #[serde(default)]
    pub modules: Vec<ModuleConfiguration>,
    #[serde(default)]
    pub work_processes: Vec<WorkProcessConfiguration>,
    /// The calls to compiled units the node's own Locations attach by name
    /// ([`step`], ADR-0066 amendment 2026-10-22).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preparation_steps: Vec<StepEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub promotions: Vec<StepEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub demotions: Vec<StepEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transformations: Vec<StepEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub debatches: Vec<StepEntry>,
    /// What work is spread over, declared once for the cluster
    /// (`correlation`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub correlations: Vec<Correlation>,
    /// Where Xmip starts working — runtime-model.md. Added 2026-09-05 so a
    /// node has all three stages of the message path, not only Process.
    #[serde(default)]
    pub receive_locations: Vec<ConfiguredLocation>,
    /// Where a Message leaves.
    #[serde(default)]
    pub send_locations: Vec<ConfiguredLocation>,
    /// The Xmip Applications this node runs, each with the environment's
    /// side of what it declares (ADR-0064). Empty when the node binds none.
    #[serde(default)]
    pub applications: Vec<ApplicationBinding>,
    /// The Xmip Applications held as sections of `cluster.xmip`,
    /// `[[xmip_applications]]` ([`section`], ADR-0064 amendment
    /// 2026-10-03): those this node's bindings name, as the slice gives
    /// them. A binding binds the section of its name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub xmip_applications: Vec<ApplicationSection>,
    /// `[[parties]]`: the Parties the cluster recognizes, each with its
    /// identities ([`party`], ADR-0019). Empty when it names none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parties: Vec<PartyConfiguration>,
    /// What each of Xmip Storage's three data domains is kept on, each
    /// its storage and its connection ([`database`], the owner,
    /// 2026-10-10). Absent, the embedded Storage node's own, under the
    /// node's data directory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<DomainConfiguration>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub administration: Option<DomainConfiguration>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audit: Option<DomainConfiguration>,
    /// The key store an embedded Storage node's records are sealed under
    /// ([`store`], ADR-0018 amendments 2026-09-30 and 2026-10-03). Absent,
    /// the platform's, keeping its keys in the installed layout's place.
    #[serde(default, skip_serializing_if = "StoreConfiguration::is_default")]
    pub store: StoreConfiguration,
    /// How long a Storage node keeps what it keeps, and the archive it goes
    /// to then ([`retention`], ADR-0040). Absent, it is all kept.
    #[serde(default, skip_serializing_if = "RetentionConfiguration::is_default")]
    pub retention: RetentionConfiguration,
    /// The Storage nodes this node reaches Xmip Storage at, round robin
    /// ([`storage`], `deployment-model.md` section 7), and the database
    /// server a Storage node is in front of.
    #[serde(default, skip_serializing_if = "StorageConfiguration::is_default")]
    pub storage: StorageConfiguration,
    /// `[tuning]`: every outward and hardware assumption the node runs by —
    /// the TCP segment, the segments a chunk holds, the receive pool, the
    /// Storage client's timeout and pass-over (ADR-0031, amendment
    /// 2026-10-03). Which keys there are, their kinds, bounds and defaults
    /// are the runtime's declaration, which reads the table as a
    /// technology reads a Location's settings; empty, every default.
    #[serde(default, skip_serializing_if = "LocationSettings::is_empty")]
    pub tuning: LocationSettings,
    /// `[provision.<purpose>]`: where the node's certificates come from, and
    /// on the node whose authority signs a person's request,
    /// `[provision.operator]` (ADR-0034, amendment 2026-10-15). Each table
    /// as written, read through `xmip-core-provision`'s reading of it; empty
    /// where the document names none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub provision: BTreeMap<String, LocationSettings>,
    /// `[operate]`: the node's operate listener, where a surface on this
    /// machine, at the local endpoint, or on another, at the network
    /// address, reads, follows and acts on it ([`operate`], ADR-0067).
    /// Absent, the node serves none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operate: Option<OperateConfiguration>,
    /// `[proxy]`: the proxy IT names for the node here, where it names one
    /// here rather than in the machine's settings, and the reverse proxies
    /// trusted in front of its Receive Locations ([`proxy`], ADR-0079).
    /// Absent, the machine's settings alone, and no proxy trusted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<ProxyConfiguration>,
}

impl XmipConfigurationDocument {
    /// The three data domains' tables, by the word each is named by, in
    /// the order runtime, administration, audit; `None` where one is left
    /// out.
    #[must_use]
    pub fn domains(&self) -> [(&'static str, Option<&DomainConfiguration>); 3] {
        [
            ("runtime", self.runtime.as_ref()),
            ("administration", self.administration.as_ref()),
            ("audit", self.audit.as_ref()),
        ]
    }
}

/// A Receive Location or a Send Location, as configured. One shape for both:
/// a name, the address it is entered by — `sftp://party-x@host/in`,
/// `https://party-x.example/orders`, `C:\drop` — and whether it starts. The
/// two have no default; the address's scheme chooses the transport that
/// moves it ([`ConfiguredLocation::scheme`]), and it starts unless `start`
/// says `false`, when it is known and not started, [`NOT_STARTED`] (ADR-0064,
/// amendment 2026-10-28). `secret` names the secret the Location presents to
/// the party it connects to — by name, never the secret, which the
/// Administration Database keeps (ADR-0019, amendment 2026-10-29) — and is
/// absent where it presents none. `party` names, on a Send Location, the
/// Party whose `send` identities it presents instead, the first holder
/// found on the Location, its Send Port, its Send Port Group, then Xmip's
/// own ([`presenting`]; ADR-0019 clause 3, amendment 2026-12-03); a
/// Location names one of the two, never both.
/// `settings` is what the transport takes beyond the address, `contract` the
/// contract module a Stream is held to and `contract_settings` what that
/// takes: each table read through its technology's own declaration
/// ([`settings::location_problems`], ADR-0064 amendment 2026-09-26), and
/// empty or absent where the Location gives none. `accept` is what a
/// Receive Location takes ([`Accept`]) and `limits` how much of it each second
/// ([`ReceiveLimits`]); a Send Location presents and gives neither. A key the
/// Location does not read is refused, never ignored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfiguredLocation {
    pub name: String,
    #[serde(default = "starts")]
    pub start: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub address: String,
    /// Reusable endpoint on party (outgoing) or accept.party (incoming).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<String>,
    /// Display only. Never selects a credential or restricts admission.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_party: Option<String>,
    /// The environment's external machine and the Parties it serves, for observation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_peer: Option<ExternalPeer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub party: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract: Option<String>,
    #[serde(default, skip_serializing_if = "LocationSettings::is_empty")]
    pub settings: LocationSettings,
    /// The encoding its text is in on the wire, by name: read through
    /// [`ConfiguredLocation::text_encoding`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
    #[serde(default, skip_serializing_if = "LocationSettings::is_empty")]
    pub contract_settings: LocationSettings,
    #[serde(default, skip_serializing_if = "Accept::is_empty")]
    pub accept: Accept,
    /// How much a Receive Location takes each second, and how long it keeps
    /// its receipts. A Send Location has none.
    #[serde(default, skip_serializing_if = "ReceiveLimits::is_empty")]
    pub limits: ReceiveLimits,
    /// Its Preparation Steps in order, its Transformation, its Demotion
    /// and, on receive, its Promotion and Debatch, each by its
    /// entry's name ([`step`], ADR-0066 amendments 2026-10-22 and
    /// 2026-10-27).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prepare: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debatch: Option<String>,
    /// A Send Location's Correlation ([`correlation`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation: Option<String>,
}

impl ConfiguredLocation {
    /// What a Location's keys mean, in the words an editor's hover and a
    /// designer show beside the key (`xmip-core-operate`'s `design::keys`).
    pub const MEANINGS: [(&'static str, &'static str); 7] = [
        source_party::MEANING,
        (ReceiveLimits::KEY, ReceiveLimits::MEANING),
        (
            "connection",
            "The named connection on party (outgoing) or accept.party (incoming). \
             It supplies the address, transport and Secret reference.",
        ),
        (
            "secret",
            "The name of the secret the Location presents to the party it connects to, \
             never the secret itself: the Administration Database keeps it, a password, \
             a key or a certificate. Its own, found first: a Send Location naming it \
             presents it, whatever its Send Port or Send Port Group names.",
        ),
        (presenting::PARTY, presenting::LOCATION_PARTY),
        (encoding::ENCODING, encoding::LOCATION_ENCODING),
        (
            "external_peer",
            "The external machine and associated Parties from the environment, \
            shown in Topology; observation metadata that grants no access rights.",
        ),
    ];
}

/// Read a node configuration document, the signature its cluster put under
/// it taken apart from it and not checked ([`signed::split`]). The error is
/// the TOML reader's own words, line and column included.
///
/// # Errors
/// When the text is not TOML, lacks a key the document requires, holds a
/// table or key it does not know, or is a cluster's `cluster.xmip`, which a
/// node reads only as its slice.
pub fn parse_toml(source: &str) -> Result<XmipConfigurationDocument, String> {
    if is_cluster(source) {
        return Err(
            "this is a cluster's cluster.xmip, which declares [nodes]; a node reads the slice \
             deployment writes it (configure::slice)"
                .to_string(),
        );
    }
    let (own, _) = signed::split(source)?;
    let mut document: XmipConfigurationDocument =
        toml::from_str(own).map_err(|error: toml::de::Error| error.to_string())?;
    connection::resolve(&mut document)?;
    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::parse_toml;
    use abi::ExtensionManifest;

    const HEAD: &str = "[service]\nname = \"n\"\ncluster_name = \"c\"\nnode_name = \"d\"\n";

    #[test]
    fn each_provision_table_is_kept_as_written_by_its_purpose() {
        let text = format!(
            "{HEAD}
[provision.operator]
authority = \"authority\"
lifetime = \"8h\"
"
        );
        let document = parse_toml(&text).expect("parses");
        let operator = &document.provision["operator"];
        assert_eq!(operator.0["lifetime"].as_str(), Some("8h"));
        assert!(parse_toml(HEAD).expect("parses").provision.is_empty());
    }

    #[test]
    fn a_node_is_offline_unless_it_declares_the_node_capability_online() {
        let offline = parse_toml(HEAD).expect("parses");
        assert_eq!(
            offline.capabilities,
            [] as [String; 0],
            "ADR-0045: offline unless said"
        );
        let online =
            parse_toml(&format!("capabilities = [\"{}\"]\n{HEAD}", node::ONLINE)).expect("parses");
        assert_eq!(online.capabilities, [node::ONLINE]);
    }

    #[test]
    fn each_data_domain_is_a_table_of_its_own_or_left_out() {
        let text = format!(
            "{HEAD}[runtime]\nstorage = \"postgresql\"\n\
             connection = \"host=db-1 port=5432 dbname=xmip_runtime\"\n\
             [audit]\nstorage = \"sqlite\"\nconnection = \"D:/Xmip/data/storage/audit.sqlite\"\n"
        );
        let document = parse_toml(&text).expect("parses");
        let domains = document.domains();
        let words: Vec<&str> = domains.iter().map(|(word, _)| *word).collect();
        assert_eq!(words, ["runtime", "administration", "audit"]);
        assert_eq!(domains[0].1.map(|d| d.storage.as_str()), Some("postgresql"));
        assert_eq!(domains[1].1, None, "left out: the embedded node's own");
        assert_eq!(domains[2].1.map(|d| d.storage.as_str()), Some("sqlite"));
        assert_eq!(
            parse_toml(&toml::to_string(&document).expect("writes")).expect("reads back"),
            document
        );
    }

    #[test]
    fn the_data_directory_is_the_layouts_unless_the_document_names_one() {
        let path = std::path::Path::new("/opt/xmip/config/node.xmip");
        let installed = parse_toml(HEAD).expect("parses");
        let layout = if cfg!(windows) {
            "/opt/xmip/data"
        } else {
            "/opt/xmip/config/../data"
        };
        assert_eq!(
            installed.service.data_directory(path),
            std::path::Path::new(layout)
        );
        // In the platform's own separators, whatever the document wrote.
        let shown = installed
            .service
            .data_directory(std::path::Path::new("config/./node.xmip"))
            .join("storage")
            .display()
            .to_string();
        let other = if cfg!(windows) { '/' } else { '\\' };
        assert!(!shown.contains(other), "{shown}");
        assert!(installed.store.is_default());
        let named = parse_toml(&format!("{HEAD}data = \"state\"\n[store]\nkeys = \"k\"\n"))
            .expect("parses");
        assert_eq!(
            named.service.data_directory(path),
            std::path::Path::new("/opt/xmip/config/state")
        );
        assert_eq!(named.store.keys.as_deref(), Some("k"));
        assert_eq!(
            parse_toml(&toml::to_string(&named).expect("writes")).expect("reads back"),
            named
        );
    }

    #[test]
    fn a_clusters_file_is_told_apart_and_not_read_as_a_node() {
        let node = crate::fixture::test_cluster().node(0).name.clone();
        let cluster = format!("{HEAD}[nodes.{node}]\n");
        assert_eq!(super::document_kind(&cluster), super::DocumentKind::Cluster);
        assert!(parse_toml(&cluster).expect_err("refused").contains("slice"));
    }

    #[test]
    fn a_table_the_document_does_not_know_is_refused_naming_it() {
        for (table, named) in [
            ("[storge]\nnodes = []\n", "storge"),
            ("[tunning]\nsegments = 44\n", "tunning"),
            ("[[send_location]]\nname = \"out\"\n", "send_location"),
            ("[environment]\nkind = \"x\"\n", "environment"),
        ] {
            let refused = parse_toml(&format!("{HEAD}{table}")).expect_err(named);
            assert!(
                refused.contains(&format!("unknown field `{named}`")),
                "{refused}"
            );
        }
    }

    #[test]
    fn a_slice_reads_with_the_signature_under_it() {
        let signature = super::signed::Signature {
            cluster: "sha256:00".to_string(),
            node: "d".to_string(),
            serial: 1,
            issued: 1,
            by: "sha256:11".to_string(),
            value: "AA==".to_string(),
        };
        let file = super::signed::joined(HEAD, &signature);
        assert_eq!(parse_toml(&file), parse_toml(HEAD));
        assert!(parse_toml(HEAD).is_ok());
    }

    #[test]
    fn a_process_that_names_no_list_reads_them_as_empty() {
        let source = format!("{HEAD}[[work_processes]]\nname = \"minimal\"\nstart = true\n");
        let document = parse_toml(&source).expect("parses");
        let process = &document.work_processes[0];
        assert_eq!(process.required_modules, [] as [String; 0]);
        assert_eq!(process.extensions, [] as [ExtensionManifest; 0]);
    }

    #[test]
    fn a_location_entered_by_its_address_starts_unless_it_says_false() {
        let source = format!(
            "{HEAD}[[receive_locations]]\nname = \"in\"\naddress = \"C:/in\"\n\
             [[send_locations]]\nname = \"out\"\naddress = \"sftp://h/out\"\nstart = false\n"
        );
        let document = parse_toml(&source).expect("an address is enough");
        assert!(document.receive_locations[0].start, "nothing means started");
        assert!(!document.send_locations[0].start);
    }

    #[test]
    fn a_location_without_an_address_is_refused_not_defaulted() {
        let source = format!("{HEAD}[[send_locations]]\nname = \"out\"\n");
        let error = parse_toml(&source).expect_err("an address is required");
        assert!(error.contains("address"), "names the missing key: {error}");
    }

    #[test]
    fn a_key_a_location_does_not_read_is_refused_not_ignored() {
        let source = format!(
            "{HEAD}[[send_locations]]\nname = \"out\"\naddress = \"sftp://h/out\"\n\
             transport = \"xmip-core-transport-sftp\"\n"
        );
        let error = parse_toml(&source).expect_err("the address chooses the transport");
        assert!(error.contains("unknown field `transport`"), "{error}");
    }

    #[test]
    fn an_escaped_string_reads_as_what_it_says_and_round_trips() {
        let source = format!(
            "{HEAD}[[receive_locations]]\nname = \"say \\\"hi\\\"\"\nstart = true\n\
             address = \"C:\\\\in\\\\t\\u00e9st\\nnext\"\n"
        );
        let document = parse_toml(&source).expect("parses");
        let location = &document.receive_locations[0];
        assert_eq!(location.name, "say \"hi\"");
        assert_eq!(location.address, "C:\\in\\t\u{e9}st\nnext");

        let written = toml::to_string(&document).expect("writes");
        assert_eq!(parse_toml(&written).expect("reads back"), document);
    }
}
