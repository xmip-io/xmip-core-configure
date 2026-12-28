//! Where a cluster's Xmip Applications run: each Receive Location, Send
//! Port and Work Process the cluster's file designs, placed on the nodes an
//! environment has by what each declares — the one placement for every
//! environment that writes no bindings by hand (ADR-0028, amendments
//! 2026-10-21 and 2026-10-22; ADR-0056, amendments 2026-11-13 and
//! 2026-11-24). The work requires its stage served ([`Placed::requirement`]):
//! a Receive Location the receive stage, a Send Port the send stage, a Work
//! Process the process stage, and a node satisfies that where one of its
//! roles serves it, a node declaring the three stage roles serving every
//! stage (`node::Capability::satisfies`). Work naming Node capabilities in its
//! `requires` (`crate::port::REQUIRES`) requires a node declaring each of
//! them too, as its `[nodes.<name>] capabilities` says
//! (`crate::cluster::capabilities`). Each Receive Location and unranked Send Port
//! goes to one node, round robin in the file's order over the nodes present
//! that satisfy it (`xcluster::place`), one rotation for each requirement,
//! so work requiring more never moves the turn of work requiring less; each
//! Work Process to every node present that satisfies it (`xcluster::every`),
//! which share its turns through Xmip Storage. A ranked Send Port or Work
//! Process lists all eligible executors in descending execution priority.
//! Work no node present
//! satisfies is refused, naming the requirement, every node considered and
//! the work (ADR-0056 clause 4), never left unplaced. Nothing reads meaning
//! from a node's name: a name only says which node of the file it is.
//!
//! The System Tests place the nodes they start on one computer by it, over
//! folders of its run; `xmip-service --slice --bind` places a node on a
//! virtual machine of its own by it, over the far ends the cluster file's
//! `[environment.far_ends]` names ([`far_end`]); and the System Tests and the
//! Systems Tests drive what they placed, so the two can never place
//! differently.

pub mod far_ends;
pub mod refused;
pub mod running;
mod written;

pub use written::{quoted, written};

use node::{Requirement, Stage};
use xcluster::{Candidate, Rotation, Unplaced};

use crate::{cluster, section};
use refused::{Refused, Untaken};

/// The port the Parties' far end is served on where an address names none.
pub const FAR_END_PORT: u16 = 7422;

/// The three lists of an Application a placement is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placed {
    /// A Receive Location.
    Receive,
    /// A Send Port.
    Send,
    /// A Work Process.
    Process,
}

impl Placed {
    /// The list's key in a binding.
    #[must_use]
    pub const fn list(self) -> &'static str {
        match self {
            Self::Receive => "receive_locations",
            Self::Send => "send_ports",
            Self::Process => "work_processes",
        }
    }

    /// The stage of the message path the work serves.
    #[must_use]
    pub const fn stage(self) -> Stage {
        match self {
            Self::Receive => Stage::Receive,
            Self::Send => Stage::Send,
            Self::Process => Stage::Process,
        }
    }

    /// What the work requires of a node that takes it (ADR-0056 clause 3):
    /// its stage served, to which [`placements`] adds the Node capabilities
    /// its `requires` names. No design says its work reaches off the machine,
    /// so none requires the online capability yet.
    #[must_use]
    pub const fn requirement(self) -> Requirement {
        Requirement::serving(self.stage())
    }

    /// What one is called, in a refusal and in a Report: `Receive Location`.
    #[must_use]
    pub const fn said(self) -> &'static str {
        match self {
            Self::Receive => "Receive Location",
            Self::Send => "Send Port",
            Self::Process => "Work Process",
        }
    }
}

/// One Receive Location, Send Port or Work Process, and a node that takes
/// it: a Work Process is placed once for each node that runs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub placed: Placed,
    /// The Application that designs it.
    pub application: String,
    pub name: String,
    pub node: String,
    /// The Receive Port a Receive Location belongs to, as its design names
    /// it: where its node publishes it, beneath that Port (ADR-0027,
    /// amendment 2026-12-09). None for a Location of no Port, a Send Port
    /// and a Work Process.
    pub port: Option<String>,
}

impl Placement {
    /// The work it places, as a Report says it: `the Send Port 'To A' of
    /// 'Orders'`.
    #[must_use]
    pub fn said(&self) -> String {
        refused::said(self.placed, &self.name, &self.application)
    }

    /// Its name as a folder's, or a far end user's ([`far_ends::folded`]).
    #[must_use]
    pub fn folded(&self) -> String {
        far_ends::folded(&self.name)
    }
}

/// What stands between a node and the Parties' far ends where its
/// environment declares one: the far end it lets a Location placed on the
/// node reach, or be reached by. Placement never reads one; it binds each
/// Location through it ([`far_ends::bound`]), and a firewall is one
/// (`xmip-core-firewall`; ADR-0072, amendment 2026-12-09).
pub trait Gate {
    /// The far end `placement` goes to behind it, as it crosses: none where
    /// nothing names one, and the far end of its turn is taken.
    fn opens(&self, placement: &Placement) -> Option<&str>;
}

/// How one placement is bound: the address, whose scheme chooses the
/// technology, the settings beyond it, the secret it presents where it
/// names one, and whether it accepts what the circumstance of its drop
/// identifies — a Receive Location's, where nothing else is presented.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub address: String,
    pub external_peer: Option<crate::ExternalPeer>,
    pub settings: Vec<(String, String)>,
    /// The name of the secret it presents (`secret = "<name>"`).
    pub secret: Option<String>,
    pub accepting: bool,
}

/// The nodes of `present` with what `cluster` declares for each
/// (`cluster::capabilities`), in the file's order: what an environment's
/// nodes are placed by.
///
/// # Errors
///
/// Where the file does not read, or `present` names a node it does not
/// declare.
pub fn present(
    cluster: &str,
    present: &[String],
) -> Result<Vec<(String, node::Capability)>, String> {
    let declared = cluster::capabilities(cluster)?;
    if let Some(stranger) = present
        .iter()
        .find(|name| !declared.iter().any(|(node, _)| node == *name))
    {
        let names: Vec<&str> = declared.iter().map(|(node, _)| node.as_str()).collect();
        return Err(format!(
            "{stranger} is no node of the cluster's file, which declares {}",
            names.join(", ")
        ));
    }
    Ok(declared
        .into_iter()
        .filter(|(node, _)| present.contains(node))
        .collect())
}

/// Every Receive Location, Send Port and Work Process `cluster` designs,
/// each Application's in that order and in the file's, placed over `nodes`
/// by what each declares, in the file's order whatever order `nodes` is
/// given in: a Receive Location or Send Port on the one node the rotation
/// of its requirement gives it, a Work Process on every node satisfying it.
///
/// # Errors
///
/// Where the file's Applications or nodes do not read, or work no node of
/// `nodes` satisfies: REFUSED, a sentence for each requirement unmet,
/// naming it, every node considered with what it declares, and the work not
/// placed; work whose `requires` is no list of Node capabilities, refused
/// in the same way; and two Locations whose names fold alike
/// ([`Placement::folded`]), naming both.
pub fn placements<C: Candidate>(cluster: &str, nodes: &[C]) -> Result<Vec<Placement>, String> {
    let (placed, refused) = placing(cluster, nodes)?;
    if !refused.is_empty() {
        return Err(refused::said_all(&refused));
    }
    refused::folded_alike(&placed).map_or(Ok(placed), Err)
}

/// [`placements`]' one placing: the work placed, and each sentence refusing
/// work no node of `nodes` satisfies with the work it refuses
/// ([`refused`]).
///
/// # Errors
/// Where the file's Applications or nodes do not read.
pub fn placing<C: Candidate>(
    cluster: &str,
    nodes: &[C],
) -> Result<(Vec<Placement>, Refused), String> {
    let declared = cluster::declared(cluster, &crate::document::read(cluster)?)?;
    let priorities = crate::execution::priorities(&declared)?;
    let mut nodes: Vec<&C> = nodes.iter().collect();
    nodes.sort_by_key(|one| {
        let at = declared.iter().position(|(node, _)| node == one.node());
        at.unwrap_or(declared.len())
    });
    let mut rotations: Vec<(Requirement, Rotation)> = Vec::new();
    let mut placed = Vec::new();
    let mut refused: Refused = Vec::new();
    for application in section::applications(cluster)? {
        let receives = application
            .receive_locations
            .iter()
            .map(|one| (Placed::Receive, &one.name, &one.requires, &one.receive_port));
        let sends = application
            .send_ports
            .iter()
            .map(|one| (Placed::Send, &one.name, &one.requires, &None));
        let processes = application
            .work_processes
            .iter()
            .map(|one| (Placed::Process, &one.name, &one.requires, &None));
        for (kind, name, requires, port) in receives.chain(sends).chain(processes) {
            let on = application
                .requirement(kind, name, requires)
                .and_then(|requirement| {
                    let unplaced = |unplaced: Unplaced| unplaced.to_string();
                    if kind != Placed::Receive && !priorities.is_empty() {
                        let mut eligible =
                            xcluster::every(requirement.clone(), &nodes).map_err(unplaced)?;
                        if eligible
                            .iter()
                            .any(|one| priorities.contains_key(one.node()))
                        {
                            eligible.sort_by_key(|one| {
                                std::cmp::Reverse(
                                    priorities.get(one.node()).copied().unwrap_or_default(),
                                )
                            });
                            return Ok(eligible);
                        }
                    }
                    if kind == Placed::Process {
                        return xcluster::every(requirement, &nodes).map_err(unplaced);
                    }
                    let held = rotations.iter().position(|(held, _)| *held == requirement);
                    let at = held.unwrap_or_else(|| {
                        rotations.push((requirement.clone(), Rotation::new()));
                        rotations.len() - 1
                    });
                    xcluster::place(requirement, &nodes, &rotations[at].1)
                        .map(|one| vec![one])
                        .map_err(unplaced)
                });
            match on {
                Ok(on) => placed.extend(on.into_iter().map(|node| Placement {
                    placed: kind,
                    application: application.name.clone(),
                    name: name.clone(),
                    node: node.node().to_string(),
                    port: port.clone(),
                })),
                Err(sentence) => {
                    let work = Untaken {
                        placed: kind,
                        application: application.name.clone(),
                        name: name.clone(),
                    };
                    refused::refuse(&mut refused, sentence, work);
                }
            }
        }
    }
    Ok((placed, refused))
}

/// Each placement over SFTP on the Parties' far end at `host` — `host` or
/// `host:port`, [`FAR_END_PORT`] where it names none — as a user of its
/// own, the user's directory its folder there, presenting the password its
/// secret [`far_end_secret`] holds, which the far end checks; a Receive
/// Location accepting the circumstance of what it fetches, as a drop
/// folder's.
pub fn far_end(host: &str) -> impl Fn(&Placement) -> Binding + '_ {
    move |placement| Binding {
        address: format!("sftp://{}@{}", placement.folded(), with_port(host)),
        external_peer: Some(crate::ExternalPeer {
            name: host.to_string(),
            parties: Vec::new(),
        }),
        settings: vec![("timeout".to_string(), "10s".to_string())],
        secret: Some(far_end_secret(placement)),
        accepting: placement.placed == Placed::Receive,
    }
}

/// The name of the secret a placement presents to the Parties' far end:
/// `far-end.<folded name>`, set on its node by whoever serves the far end.
#[must_use]
pub fn far_end_secret(placement: &Placement) -> String {
    format!("far-end.{}", placement.folded())
}

/// `host` with [`FAR_END_PORT`] where it names no port of its own.
fn with_port(host: &str) -> String {
    let named = host
        .rsplit_once(':')
        .is_some_and(|(before, port)| !before.ends_with(':') && port.parse::<u16>().is_ok());
    if named {
        host.to_string()
    } else if host.contains(':') {
        format!("[{host}]:{FAR_END_PORT}")
    } else {
        format!("{host}:{FAR_END_PORT}")
    }
}

/// `cluster` with every Application it designs placed over `present` and
/// bound over the Parties' far ends `far_ends`, each Receive Location
/// listening on its node where `listening`, behind `gate` where the file
/// names one, its firewall ([`far_ends::bound`]): the file `xmip-service
/// --slice --bind` slices. One far end serves every Location.
///
/// # Errors
///
/// As [`placements`], and where no far end is named.
pub fn at_far_ends(
    cluster: &str,
    present: &[String],
    far_ends: &[String],
    listening: bool,
    gate: Option<&dyn Gate>,
) -> Result<String, String> {
    if far_ends.is_empty() {
        return Err("no far end is named to bind the Locations to".to_string());
    }
    let placed = placements(cluster, &self::present(cluster, present)?)?;
    let mut bound = far_ends::bound(&placed, far_ends, listening, gate);
    for (_, binding) in &mut bound {
        if let Some(peer) = &binding.external_peer {
            binding.external_peer = Some(crate::ExternalPeer::of(cluster, &peer.name)?);
        }
    }
    let binding = |placement: &Placement| {
        bound.iter().find(|(one, _)| one == placement).map_or_else(
            || far_end(&far_ends[0])(placement),
            |(_, binding)| binding.clone(),
        )
    };
    with_bindings(cluster, &written(&placed, binding))
}

/// Install the bindings for a deployment once, replacing any design-time
/// addresses. The logical Applications remain the source of placement.
///
/// # Errors
/// Returns the TOML error if the source cannot be read or written.
pub fn with_bindings(cluster: &str, bindings: &str) -> Result<String, String> {
    let mut document = cluster
        .parse::<toml::Table>()
        .map_err(|why| why.to_string())?;
    if document.remove("applications").is_none() {
        return Ok(format!("{cluster}\n{bindings}"));
    }
    let source = toml::to_string(&document).map_err(|why| why.to_string())?;
    Ok(format!("{source}\n{bindings}"))
}

#[cfg(test)]
mod tests {
    use std::assert_matches;
    use std::fmt::Write as _;

    use super::*;
    use crate::fixture::test_cluster;

    /// The three stage roles together: a node serving every stage.
    const WHOLE: &str = "receiving,work-processing,sending";

    /// The roles of the five nodes [`file`] declares, in the test cluster's
    /// order of its first five nodes.
    const ROLES: [&str; 5] = ["receiving", WHOLE, "sending", "storage", "work-processing"];

    /// A file of five nodes, each declaring the role `roles` gives it, and
    /// one Application of three Receive Locations, two Send Ports and a
    /// Work Process.
    fn file(roles: [&str; 5]) -> (String, [String; 5]) {
        file_in([0, 1, 2, 3, 4], roles)
    }

    /// [`file`], its nodes written in `order`, the places of the test
    /// cluster's: the file's order, whatever the nodes are called.
    fn file_in(order: [usize; 5], roles: [&str; 5]) -> (String, [String; 5]) {
        let cluster = test_cluster();
        let names = [0, 1, 2, 3, 4].map(|place| cluster.node(place).name.clone());
        let mut nodes = String::new();
        for at in order {
            write!(nodes, "[nodes.{}]\nroles = \"{}\"\n", names[at], roles[at])
                .expect("a String takes what is written");
        }
        let text = format!(
            "{nodes}[[xmip_applications]]\nname = \"Orders\"\n\
             [[xmip_applications.receive_ports]]\nname = \"In\"\n\
             [[xmip_applications.receive_locations]]\nname = \"From A\"\nreceive_port = \"In\"\n\
             depth = \"light\"\n\
             [[xmip_applications.receive_locations]]\nname = \"From B\"\nreceive_port = \"In\"\n\
             depth = \"light\"\n\
             [[xmip_applications.receive_locations]]\nname = \"From C\"\nreceive_port = \"In\"\n\
             depth = \"light\"\n\
             [[xmip_applications.send_ports]]\nname = \"To A\"\n\
             [[xmip_applications.send_ports]]\nname = \"To B\"\n\
             [[xmip_applications.work_processes]]\nname = \"Confirm\"\nmodule = \"confirming\"\n\
             unit = \"confirm\"\n[xmip_applications.work_processes.settings]\nlimit = \"3\"\n"
        );
        (text, names)
    }

    /// What `placed` puts where: each piece of work by its name, on its
    /// node.
    fn on(placed: &[Placement]) -> Vec<(&str, &str)> {
        placed
            .iter()
            .map(|one| (one.name.as_str(), one.node.as_str()))
            .collect()
    }

    #[test]
    fn a_subscription_adds_requirements_before_priority_and_never_names_a_worker() {
        let (source, names) = file([WHOLE, "sending", "sending", "receiving", "sending"]);
        let mut text = source.replace(
            "name = \"To A\"",
            "name = \"To A\"\nrequires = ['outbound']",
        );
        for (index, (priority, caps)) in [
            (2, "['outbound','invoice']"),
            (20, "['outbound']"),
            (5, "['invoice','outbound']"),
            (40, "['invoice','outbound']"),
            (50, "['invoice']"),
        ]
        .iter()
        .enumerate()
        {
            let key = format!("[nodes.{}]", names[index]);
            text = text.replace(
                &key,
                &format!("{key}\nexecution_priority = {priority}\ncapabilities = {caps}"),
            );
        }
        text.push_str(
            r#"
[[xmip_applications.subscriptions]]
id = "Invoices"
destination = { send-port = "To A" }
requires = ["invoice"]
filter = "MessageType = 'Invoice'"
"#,
        );
        let nodes = cluster::capabilities(&text).expect("declarations");
        let workers = |available: &[(String, node::Capability)]| {
            placements(&text, available)
                .expect("placed")
                .into_iter()
                .filter(|placement| placement.name == "To A")
                .map(|placement| placement.node)
                .collect::<Vec<_>>()
        };
        assert_eq!(workers(&nodes[..2]), [names[0].clone()]);
        assert_eq!(workers(&nodes), [names[2].clone(), names[0].clone()]);
        let invalid = format!("{text}node = '{}'\n", names[4]);
        assert!(placements(&invalid, &nodes).is_err());
        assert!(placements(&text.replace("priority = 2", "priority = -2"), &nodes).is_err());
    }

    #[test]
    fn work_goes_round_the_nodes_serving_its_stage_and_a_work_process_to_each() {
        let (text, names) = file(ROLES);
        let [first, second, third, fourth, fifth] = names.each_ref().map(String::as_str);
        let placed = placements(&text, &present(&text, &names).expect("declared")).expect("placed");
        assert_eq!(
            on(&placed),
            [
                ("From A", first),
                ("From B", second),
                ("From C", first),
                ("To A", second),
                ("To B", third),
                ("Confirm", second),
                ("Confirm", fifth),
            ]
        );
        assert!(placed[5..].iter().all(|one| one.placed == Placed::Process));
        // Only the nodes present take anything.
        let two = present(&text, &[fourth.to_string(), second.to_string()]).expect("declared");
        let alone = placements(&text, &two).expect("placed");
        assert!(alone.iter().all(|one| one.node == second), "{alone:?}");
        assert_eq!(alone.len(), 6);
        let refused = present(&text, &["no-such-node".to_string()]).expect_err("stranger");
        assert!(refused.contains("no-such-node is no node"), "{refused}");
    }

    /// Placement goes round the nodes in the file's order, never their
    /// names' order, whatever order it is handed them in (open problem
    /// 104).
    #[test]
    fn work_goes_round_the_nodes_in_the_file_s_order_never_their_names() {
        let (text, names) = file_in([4, 3, 2, 1, 0], ROLES);
        let [first, second, third, _, fifth] = names.each_ref().map(String::as_str);
        let declared = present(&text, &names).expect("declared");
        let placed = placements(&text, &declared).expect("placed");
        assert_eq!(
            on(&placed),
            [
                ("From A", second),
                ("From B", first),
                ("From C", second),
                ("To A", third),
                ("To B", second),
                ("Confirm", fifth),
                ("Confirm", second),
            ]
        );
        let mut handed = declared;
        handed.reverse();
        assert_eq!(placements(&text, &handed).expect("placed"), placed);
    }

    /// Work requiring Node capabilities goes only to the nodes declaring
    /// each of them, its own turn apart from work requiring less; where
    /// none does, or a word is none, it is refused naming the work
    /// (ADR-0056, amendment 2026-11-24).
    #[test]
    fn work_requiring_node_capabilities_goes_only_to_the_nodes_declaring_them() {
        let (text, names) = file(ROLES);
        let [first, second, third, _, fifth] = names.each_ref().map(String::as_str);
        let text = text
            .replace(
                &format!("roles = \"{WHOLE}\"\n"),
                &format!("roles = \"{WHOLE}\"\ncapabilities = [\"firewall-party-a\"]\n"),
            )
            .replace(
                "roles = \"work-processing\"\n",
                "roles = \"work-processing\"\ncapabilities = [\"confirm-module\"]\n",
            )
            .replace(
                "name = \"From A\"\n",
                "name = \"From A\"\nrequires = [\"firewall-party-a\"]\n",
            )
            .replace(
                "unit = \"confirm\"\n",
                "unit = \"confirm\"\nrequires = [\"confirm-module\"]\n",
            );
        let placed = placements(&text, &present(&text, &names).expect("declared")).expect("placed");
        assert_eq!(
            on(&placed),
            [
                ("From A", second),
                ("From B", first),
                ("From C", second),
                ("To A", second),
                ("To B", third),
                ("Confirm", fifth),
            ]
        );
        let required = "requires = [\"firewall-party-a\"]";
        let nowhere = text.replace(required, "requires = [\"firewall-party-z\"]");
        let two = [first.to_string(), second.to_string()];
        let refused = placements(&nowhere, &present(&nowhere, &two).expect("declared"))
            .expect_err("no node declares it");
        assert!(
            refused.starts_with(&format!(
                "REFUSED: no node satisfies work requiring serving Receive, firewall-party-z; \
                 considered {first} (receiving; declares none), {second} ({WHOLE}; declares \
                 firewall-party-a). Not placed: the Receive Location 'From A' of 'Orders'."
            )),
            "{refused}"
        );
        let wrong = text.replace(required, "requires = [\"Firewall\"]");
        let refused =
            placements(&wrong, &present(&wrong, &names).expect("declared")).expect_err("no word");
        assert!(
            refused.starts_with("REFUSED: 'Firewall' is no Node capability")
                && refused.ends_with("Not placed: the Receive Location 'From A' of 'Orders'."),
            "{refused}"
        );
    }

    #[test]
    fn a_node_is_chosen_by_its_roles_and_never_its_name() {
        let (text, names) = file(["sending", "work-processing", "receiving", "storage", WHOLE]);
        let [first, second, third, _, fifth] = names.each_ref().map(String::as_str);
        let placed = placements(&text, &present(&text, &names).expect("declared")).expect("placed");
        assert_eq!(
            on(&placed),
            [
                ("From A", third),
                ("From B", fifth),
                ("From C", third),
                ("To A", first),
                ("To B", fifth),
                ("Confirm", second),
                ("Confirm", fifth),
            ]
        );
    }

    #[test]
    fn work_no_node_present_satisfies_is_refused_naming_both_sides_and_the_work() {
        let (text, names) = file(ROLES);
        let (first, fourth) = (&names[0], &names[3]);
        let two = [first.clone(), fourth.clone()];
        let refused = placements(&text, &present(&text, &two).expect("declared"))
            .expect_err("nothing sends or processes");
        let considered = format!("considered {first} (receiving), {fourth} (storage).");
        assert_eq!(
            refused,
            format!(
                "REFUSED: no node satisfies work requiring serving Send; {considered} Not placed: \
                 the Send Port 'To A' of 'Orders', the Send Port 'To B' of 'Orders'.\n\
                 REFUSED: no node satisfies work requiring serving Work Process; {considered} \
                 Not placed: the Work Process 'Confirm' of 'Orders'."
            )
        );
        assert_eq!(
            at_far_ends(&text, &two, &["10.77.0.1".to_string()], false, None)
                .expect_err("refused the same"),
            refused,
            "--slice --bind refuses as the placement does"
        );
        let none: [(String, node::Capability); 0] = [];
        let alone = placements(&text, &none).expect_err("no node at all");
        assert!(alone.contains("considered none. Not placed: the Receive Location 'From A'"));
    }

    #[test]
    fn the_far_end_binds_each_as_a_user_of_its_own_and_every_node_slices() {
        let (text, names) = file(ROLES);
        let whole =
            at_far_ends(&text, &names, &["10.77.0.1".to_string()], false, None).expect("placed");
        let rebound = at_far_ends(&whole, &names, &["10.77.0.2".to_string()], false, None)
            .expect("replace design addresses");
        assert!(!rebound.contains("10.77.0.1"));
        assert!(rebound.contains("10.77.0.2"));
        let parsed: toml::Table = whole.parse().expect("TOML");
        let bound = &parsed["applications"][0];
        let first = &bound["receive_locations"][0];
        assert_eq!(
            first["address"].as_str(),
            Some("sftp://from-a@10.77.0.1:7422")
        );
        assert_matches!(first.get("transport"), None, "the scheme chooses it");
        assert_matches!(
            first["settings"].get("user"),
            None,
            "the address names the user"
        );
        assert_eq!(first["secret"].as_str(), Some("far-end.from-a"));
        assert_eq!(
            first["accept"]["mechanism"][0].as_str(),
            Some("circumstance")
        );
        let port = &bound["send_ports"][0];
        assert_eq!(port["address"].as_str(), Some("sftp://to-a@10.77.0.1:7422"));
        assert_matches!(port.get("accept"), None, "a Send Port accepts nothing");
        let process = bound["work_processes"]
            .as_array()
            .expect("its Work Processes");
        let nodes: Vec<&str> = process
            .iter()
            .filter_map(|one| one["node"].as_str())
            .collect();
        assert_eq!(nodes, [names[1].as_str(), names[4].as_str()]);
        assert!(
            process
                .iter()
                .all(|one| one.as_table().is_some_and(|it| it.len() == 2)),
            "a Work Process is bound by its name and node alone: {process:?}"
        );
        for node in &names {
            crate::slice_named(&whole, node, "placed").expect("slices");
        }
        assert_eq!(with_port("ca:9000"), "ca:9000");
        assert_eq!(with_port("::1"), "[::1]:7422");
    }

    /// A folder, a far end user and a secret are a Location's name folded,
    /// so two that fold alike are refused, a Send Port among them.
    #[test]
    fn two_locations_whose_names_fold_alike_are_refused_naming_both() {
        let (text, names) = file(ROLES);
        let present = present(&text, &names).expect("declared");
        for alike in ["from-a", "FROM A"] {
            let text = text.replace("\"From B\"", &format!("\"{alike}\""));
            let refused = placements(&text, &present).expect_err("one folder");
            for said in ["'From A'", &format!("'{alike}'"), "'from-a'"] {
                assert!(refused.contains(said), "{said}: {refused}");
            }
        }
        let crossed = text.replace("\"From B\"", "\"to a\"");
        let refused = placements(&crossed, &present).expect_err("one far end user");
        assert!(refused.contains("the Send Port 'To A'"), "{refused}");
    }

    /// `xmip-service --slice --bind` writes what the placement places,
    /// which the System Tests drive: the two place identically.
    #[test]
    fn the_far_end_binds_exactly_what_the_placement_places() {
        let (text, names) = file(ROLES);
        let placed = placements(&text, &present(&text, &names).expect("declared")).expect("placed");
        let whole =
            at_far_ends(&text, &names, &["10.77.0.1".to_string()], false, None).expect("placed");
        let parsed: toml::Table = whole.parse().expect("TOML");
        let bound = &parsed["applications"][0];
        let mut written = Vec::new();
        for kind in [Placed::Receive, Placed::Send, Placed::Process] {
            for one in bound[kind.list()].as_array().expect("a list") {
                let said = |key: &str| one[key].as_str().expect("said").to_string();
                written.push((kind, said("name"), said("node")));
            }
        }
        let expected: Vec<(Placed, String, String)> = placed
            .into_iter()
            .map(|one| (one.placed, one.name, one.node))
            .collect();
        assert_eq!(written, expected);
    }
}
