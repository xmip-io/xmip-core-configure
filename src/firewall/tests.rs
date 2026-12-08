use super::*;

/// A cluster of two receiving nodes, a sending node, an operator and a
/// Storage node, its work placed by the firewall's capabilities.
const CLUSTER: &str = r#"
[service]
name = "xmip"

[operate]
listen = "0.0.0.0:7401"
certificate = "tls/node.pem"
key = "tls/node.key"
anchors = "tls/anchors.pem"

[storage]
nodes = ["DS1:7443"]
listen = "0.0.0.0:7443"
certificate = "tls/node.pem"
key = "tls/node.key"
anchors = "tls/anchors.pem"

[nodes.RX1]
roles = "receiving"
capabilities = ["online", "firewall-party-a"]

[nodes.RX2]
roles = "receiving"
capabilities = ["firewall-party-b"]

[nodes.TX1]
roles = "sending"
capabilities = ["firewall-party-a"]

[nodes.OP1]
roles = "operational"

[nodes.DS1]
roles = "storage"

[[xmip_applications]]
name = "Trade"

[[xmip_applications.receive_ports]]
name = "Orders"

[[xmip_applications.receive_locations]]
name = "Orders from Party-A"
receive_port = "Orders"
depth = "light"
requires = ["firewall-party-a"]

[[xmip_applications.receive_locations]]
name = "Orders from Party-B"
receive_port = "Orders"
depth = "light"
requires = ["firewall-party-b"]

[[xmip_applications.send_ports]]
name = "Invoices to Party-A"
requires = ["firewall-party-a"]

[environment]
firewall = "firewall.toml"
"#;

/// The firewall [`CLUSTER`] names: two senders, one receiver.
const OPENINGS: &str = r#"
[[openings]]
capability = "firewall-party-a"
direction = "inbound"
from = "EXT1"
to = "RX1"
protocol = "file"
path = "orders-from-party-a"

[[openings]]
capability = "firewall-party-b"
direction = "inbound"
from = "EXT2"
to = "RX2"
protocol = "file"
path = "orders-from-party-b"

[[openings]]
capability = "firewall-party-a"
direction = "outbound"
from = "TX1"
to = "EXT3"
protocol = "file"
path = "invoices-to-party-a"
"#;

fn firewall() -> Firewall {
    Firewall::read(OPENINGS).expect("the openings read")
}

fn path(path: &str) -> Place {
    Place::Path(path.to_string())
}

#[test]
fn an_opening_lets_its_far_end_through_and_refuses_every_other() {
    let firewall = firewall();
    let opening = firewall
        .let_through("EXT1", "RX1", &path("orders-from-party-a"))
        .expect("opened");
    assert_eq!(opening.capability, "firewall-party-a");
    assert_eq!((opening.node(), opening.far_end()), ("RX1", "EXT1"));
    let refused = firewall
        .let_through("EXT2", "RX1", &path("orders-from-party-a"))
        .expect_err("no opening");
    assert_eq!(
        refused,
        "REFUSED by the firewall: no opening lets EXT2 reach RX1 at orders-from-party-a"
    );
    assert_eq!(firewall.far_ends(Direction::Inbound), ["EXT1", "EXT2"]);
    assert_eq!(firewall.far_ends(Direction::Outbound), ["EXT3"]);
    let at = firewall.far_end_at("TX1", Direction::Outbound, &path("invoices-to-party-a"));
    assert_eq!(at, Some("EXT3"));
}

#[test]
fn a_file_that_says_an_opening_twice_or_half_is_refused() {
    let first = OPENINGS
        .split("\n\n")
        .find(|one| one.contains("EXT1"))
        .expect("first");
    let twice = format!("{OPENINGS}\n{first}\n");
    assert!(
        Firewall::read(&twice)
            .expect_err("twice")
            .contains("repeats")
    );
    let both = OPENINGS.replace(
        "path = \"orders-from-party-b\"",
        "path = \"x\"\nport = 7480",
    );
    assert!(
        Firewall::read(&both)
            .expect_err("both")
            .contains("a path or a port, one")
    );
    let sideways = OPENINGS.replace("\"outbound\"", "\"sideways\"");
    assert!(
        Firewall::read(&sideways)
            .expect_err("sideways")
            .contains("neither inbound")
    );
    let stranger = format!("{OPENINGS}colour = \"red\"\n");
    assert!(Firewall::read(&stranger).is_err());
}

#[test]
fn the_cluster_names_its_firewall_and_the_two_agree() {
    assert_eq!(
        named(CLUSTER).expect("read"),
        Some("firewall.toml".to_string())
    );
    assert_eq!(
        named("[nodes.A]\nroles = \"receiving\"\n").expect("read"),
        None
    );
    firewall().agrees(CLUSTER).expect("they agree");
}

#[test]
fn a_capability_without_its_opening_or_an_opening_without_its_capability_disagrees() {
    let stray = CLUSTER.replace(
        "roles = \"operational\"",
        "roles = \"operational\"\ncapabilities = [\"firewall-party-b\"]",
    );
    let said = firewall()
        .agrees(&stray)
        .expect_err("a capability no opening backs");
    assert!(
        said.contains("OP1 declares firewall-party-b, and no opening of it is at OP1"),
        "{said}"
    );
    let relabeled = OPENINGS.replace(
        "capability = \"firewall-party-a\"\ndirection = \"outbound\"",
        "capability = \"firewall-party-b\"\ndirection = \"outbound\"",
    );
    let relabeled = Firewall::read(&relabeled).expect("read");
    let said = relabeled
        .agrees(CLUSTER)
        .expect_err("an opening its node does not declare");
    assert!(
        said.starts_with("REFUSED: the cluster's file and its firewall disagree"),
        "{said}"
    );
    assert!(
        said.contains("TX1 does not declare firewall-party-b"),
        "{said}"
    );
    let moved = OPENINGS.replace("to = \"RX2\"", "to = \"RX1\"");
    let said = Firewall::read(&moved)
        .expect("read")
        .agrees(CLUSTER)
        .expect_err("misplaced");
    assert!(
        said.contains("Orders from Party-B on RX2 requires firewall-party-b"),
        "{said}"
    );
}

#[test]
fn a_node_s_crossings_are_tried_open_reachable_and_refused() {
    let firewall = firewall();
    let crossings = crossings(CLUSTER, "RX1", Some(&firewall)).expect("crossed");
    let tried: Vec<(&str, String, &str, &str)> = crossings
        .iter()
        .map(|one| {
            let (tried, _) = firewall.tried(one);
            (
                one.direction.word(),
                one.place.to_string(),
                one.peer.as_str(),
                tried.words(),
            )
        })
        .collect();
    let row = |direction, place: &str, peer, tried| (direction, place.to_string(), peer, tried);
    assert_eq!(
        tried,
        [
            row("inbound", "7401", "OP1", "open"),
            row("inbound", "orders-from-party-a", "EXT1", "open"),
            row("inbound", "orders-from-party-a", "EXT2", "refused"),
            row("outbound", "7443", "DS1", "reachable"),
        ]
    );
    assert!(
        crossings
            .iter()
            .skip(1)
            .take(2)
            .all(|one| one.protocol == "file")
    );
}

#[test]
fn a_storage_node_opens_to_every_other_and_an_operator_reaches_every_node() {
    let firewall = firewall();
    let storage = crossings(CLUSTER, "DS1", Some(&firewall)).expect("crossed");
    let from: Vec<&str> = storage
        .iter()
        .filter(|one| one.place == Place::Port(7443))
        .map(|one| one.peer.as_str())
        .collect();
    assert_eq!(from, ["RX1", "RX2", "TX1", "OP1"]);
    let operator = crossings(CLUSTER, "OP1", Some(&firewall)).expect("crossed");
    let reached = operator
        .iter()
        .filter(|one| one.direction == Direction::Outbound && one.place == Place::Port(7401))
        .count();
    assert_eq!(reached, 4);
}

#[test]
fn without_a_firewall_a_location_s_crossing_names_any_far_end_and_is_not_tried() {
    let crossings = crossings(CLUSTER, "TX1", None).expect("crossed");
    let last = crossings.last().expect("the Send Port's");
    assert_eq!(
        (last.peer.as_str(), last.protocol.as_str()),
        (ANY_FAR_END, NOT_DECLARED)
    );
    assert_eq!(firewall().tried(last).0, Tried::NotTried);
}
