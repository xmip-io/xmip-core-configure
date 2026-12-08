use super::*;

/// The cluster and the nodes this file's cluster is written with, each
/// found in the test cluster by what it declares (`crate::fixture`): two
/// that receive alone, one that sends alone, an operator and a Storage node.
struct Names {
    cluster: String,
    receiving: [String; 2],
    sending: String,
    operator: String,
    storage: String,
}

fn names() -> Names {
    let cluster = crate::fixture::test_cluster();
    let mut alone = cluster
        .nodes
        .iter()
        .filter(|node| node.roles == ["receiving"])
        .map(|node| node.name.clone());
    let mut next = || alone.next().expect("two nodes that receive alone");
    let receiving = [next(), next()];
    let named = |role: &str| cluster.with_role(role).name.clone();
    Names {
        cluster: cluster.name.clone(),
        receiving,
        sending: named("sending"),
        operator: named("operational"),
        storage: named("storage"),
    }
}

/// A cluster of two receiving nodes, a sending node, an operator and a
/// Storage node, its work placed by the firewall's capabilities.
fn cluster(names: &Names) -> String {
    let Names {
        cluster,
        receiving: [first, second],
        sending,
        operator,
        storage,
    } = names;
    format!(
        r#"
[service]
name = "xmip"
cluster_name = "{cluster}"

[operate]
listen = "0.0.0.0:7401"
certificate = "tls/node.pem"
key = "tls/node.key"
anchors = "tls/anchors.pem"

[storage]
nodes = ["{storage}:7443"]
listen = "0.0.0.0:7443"
certificate = "tls/node.pem"
key = "tls/node.key"
anchors = "tls/anchors.pem"

[nodes.{first}]
roles = "receiving"
capabilities = ["online", "firewall-party-a"]

[nodes.{second}]
roles = "receiving"
capabilities = ["firewall-party-b"]

[nodes.{sending}]
roles = "sending"
capabilities = ["firewall-party-a"]

[nodes.{operator}]
roles = "operational"

[nodes.{storage}]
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
"#
    )
}

/// The firewall [`cluster`] names: two senders, one receiver.
fn openings(names: &Names) -> String {
    let Names {
        receiving: [first, second],
        sending,
        ..
    } = names;
    format!(
        r#"
[[openings]]
capability = "firewall-party-a"
direction = "inbound"
from = "EXT1"
to = "{first}"
protocol = "file"
path = "orders-from-party-a"

[[openings]]
capability = "firewall-party-b"
direction = "inbound"
from = "EXT2"
to = "{second}"
protocol = "file"
path = "orders-from-party-b"

[[openings]]
capability = "firewall-party-a"
direction = "outbound"
from = "{sending}"
to = "EXT3"
protocol = "file"
path = "invoices-to-party-a"
"#
    )
}

fn firewall(names: &Names) -> Firewall {
    Firewall::read(&openings(names)).expect("the openings read")
}

fn path(path: &str) -> Place {
    Place::Path(path.to_string())
}

#[test]
fn an_opening_lets_its_far_end_through_and_refuses_every_other() {
    let names = names();
    let (first, sending) = (names.receiving[0].as_str(), names.sending.as_str());
    let firewall = firewall(&names);
    let opening = firewall
        .let_through("EXT1", first, &path("orders-from-party-a"))
        .expect("opened");
    assert_eq!(opening.capability, "firewall-party-a");
    assert_eq!((opening.node(), opening.far_end()), (first, "EXT1"));
    let refused = firewall
        .let_through("EXT2", first, &path("orders-from-party-a"))
        .expect_err("no opening");
    let words = "REFUSED by the firewall: no opening lets EXT2 reach";
    assert_eq!(refused, format!("{words} {first} at orders-from-party-a"));
    assert_eq!(firewall.far_ends(Direction::Inbound), ["EXT1", "EXT2"]);
    assert_eq!(firewall.far_ends(Direction::Outbound), ["EXT3"]);
    let at = firewall.far_end_at(sending, Direction::Outbound, &path("invoices-to-party-a"));
    assert_eq!(at, Some("EXT3"));
}

#[test]
fn a_file_that_says_an_opening_twice_or_half_is_refused() {
    let openings = openings(&names());
    let first = openings
        .split("\n\n")
        .find(|one| one.contains("EXT1"))
        .expect("first");
    let twice = format!("{openings}\n{first}\n");
    assert!(
        Firewall::read(&twice)
            .expect_err("twice")
            .contains("repeats")
    );
    let both = openings.replace(
        "path = \"orders-from-party-b\"",
        "path = \"x\"\nport = 7480",
    );
    assert!(
        Firewall::read(&both)
            .expect_err("both")
            .contains("a path or a port, one")
    );
    let sideways = openings.replace("\"outbound\"", "\"sideways\"");
    assert!(
        Firewall::read(&sideways)
            .expect_err("sideways")
            .contains("neither inbound")
    );
    let stranger = format!("{openings}colour = \"red\"\n");
    assert!(Firewall::read(&stranger).is_err());
}

#[test]
fn the_cluster_names_its_firewall_and_the_two_agree() {
    let names = names();
    let cluster = cluster(&names);
    assert_eq!(
        named(&cluster).expect("read"),
        Some("firewall.toml".to_string())
    );
    let unwalled = format!("[nodes.{}]\nroles = \"receiving\"\n", names.receiving[0]);
    assert_eq!(named(&unwalled).expect("read"), None);
    firewall(&names).agrees(&cluster).expect("they agree");
}

#[test]
fn a_capability_without_its_opening_or_an_opening_without_its_capability_disagrees() {
    let names = names();
    let (cluster, openings) = (cluster(&names), openings(&names));
    let stray = cluster.replace(
        "roles = \"operational\"",
        "roles = \"operational\"\ncapabilities = [\"firewall-party-b\"]",
    );
    let said = firewall(&names)
        .agrees(&stray)
        .expect_err("a capability no opening backs");
    let operator = &names.operator;
    assert!(
        said.contains(&format!(
            "{operator} declares firewall-party-b, and no opening of it is at {operator}"
        )),
        "{said}"
    );
    let relabeled = openings.replace(
        "capability = \"firewall-party-a\"\ndirection = \"outbound\"",
        "capability = \"firewall-party-b\"\ndirection = \"outbound\"",
    );
    let relabeled = Firewall::read(&relabeled).expect("read");
    let said = relabeled
        .agrees(&cluster)
        .expect_err("an opening its node does not declare");
    assert!(
        said.starts_with("REFUSED: the cluster's file and its firewall disagree"),
        "{said}"
    );
    let undeclared = format!("{} does not declare firewall-party-b", names.sending);
    assert!(said.contains(&undeclared), "{said}");
    let [first, second] = &names.receiving;
    let moved = openings.replace(&format!("to = \"{second}\""), &format!("to = \"{first}\""));
    let said = Firewall::read(&moved)
        .expect("read")
        .agrees(&cluster)
        .expect_err("misplaced");
    let misplaced = format!("Orders from Party-B on {second} requires firewall-party-b");
    assert!(said.contains(&misplaced), "{said}");
}

#[test]
fn a_node_s_crossings_are_tried_open_reachable_and_refused() {
    let names = names();
    let firewall = firewall(&names);
    let crossings =
        crossings(&cluster(&names), &names.receiving[0], Some(&firewall)).expect("crossed");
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
            row("inbound", "7401", names.operator.as_str(), "open"),
            row("inbound", "orders-from-party-a", "EXT1", "open"),
            row("inbound", "orders-from-party-a", "EXT2", "refused"),
            row("outbound", "7443", names.storage.as_str(), "reachable"),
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
    let names = names();
    let (cluster, firewall) = (cluster(&names), firewall(&names));
    let storage = crossings(&cluster, &names.storage, Some(&firewall)).expect("crossed");
    let from: Vec<&str> = storage
        .iter()
        .filter(|one| one.place == Place::Port(7443))
        .map(|one| one.peer.as_str())
        .collect();
    let [first, second] = &names.receiving;
    let others = [first, second, &names.sending, &names.operator].map(String::as_str);
    assert_eq!(from, others);
    let operator = crossings(&cluster, &names.operator, Some(&firewall)).expect("crossed");
    let reached = operator
        .iter()
        .filter(|one| one.direction == Direction::Outbound && one.place == Place::Port(7401))
        .count();
    assert_eq!(reached, 4);
}

#[test]
fn without_a_firewall_a_location_s_crossing_names_any_far_end_and_is_not_tried() {
    let names = names();
    let crossings = crossings(&cluster(&names), &names.sending, None).expect("crossed");
    let last = crossings.last().expect("the Send Port's");
    assert_eq!(
        (last.peer.as_str(), last.protocol.as_str()),
        (ANY_FAR_END, NOT_DECLARED)
    );
    assert_eq!(firewall(&names).tried(last).0, Tried::NotTried);
}
