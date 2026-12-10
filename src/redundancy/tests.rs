use super::*;
use crate::fixture::test_cluster;

/// The Reference Environment: every role its nodes declare with the nodes
/// declaring it, its two Storage nodes in their places, each Receive
/// Location and Send Port on one node it is able to run on, each Work
/// Process on every node able to run it, and a Send Port failing over to a
/// second Send Location.
#[test]
fn the_reference_environment_gives_each_part_as_its_file_says() {
    let cluster = test_cluster();
    let given = of(&cluster.text).expect("reads");
    for node in &cluster.nodes {
        for word in &node.roles {
            let role = NodeRole::named(word).expect("a role");
            if role == NodeRole::Storage {
                assert!(
                    given.roles.iter().all(|(held, _)| *held != role),
                    "storage gives it"
                );
                continue;
            }
            let (_, nodes) = given
                .roles
                .iter()
                .find(|(held, _)| *held == role)
                .expect("listed");
            assert!(nodes.contains(&node.name), "{word}: {nodes:?}");
        }
    }
    let storage = cluster.with_role("storage");
    assert!(
        given
            .storage
            .nodes
            .iter()
            .any(|(node, _)| *node == storage.name),
        "{:?}",
        given.storage
    );
    assert_eq!(given.storage.listed.len(), given.storage.nodes.len());
    assert_eq!(given.storage.nodes[0].1, 0, "the first listed");
    assert!(!given.work.is_empty(), "the work is listed");
    for one in &given.work {
        assert!(
            one.runs_on.iter().all(|node| one.able.contains(node)),
            "{one:?}"
        );
        match one.placed {
            Placed::Process => assert_eq!(one.runs_on, one.able, "{one:?}"),
            _ => assert_eq!(one.runs_on.len(), 1, "{one:?}"),
        }
    }
    assert!(
        given.work.iter().any(|one| one.able.len() == 1),
        "work one node alone may take"
    );
    assert!(
        given
            .sends
            .iter()
            .any(|send| { send.leaves_by.len() > 1 && send.failover == Some(Failover::Next) })
    );
}

/// A file of one node each: one role with one node, one Storage node, and
/// work requiring what no node declares, which no node is able to take.
#[test]
fn a_part_only_one_of_which_stands_is_given_as_one() {
    let cluster = test_cluster();
    let [one, two] = [0, 1].map(|place| cluster.node(place).name.clone());
    let text = format!(
        "[storage]\nnodes = [\"{two}:7443\"]\n\
         [nodes.{one}]\nroles = \"receiving, sending\"\n[nodes.{two}]\nroles = \"storage\"\n\
         [[xmip_applications]]\nname = \"Orders\"\n\
         [[xmip_applications.receive_ports]]\nname = \"In\"\n\
         [[xmip_applications.receive_locations]]\nname = \"From A\"\nreceive_port = \"In\"\n\
         depth = \"light\"\nrequires = [\"firewall-party-z\"]\n\
         [[xmip_applications.send_ports]]\nname = \"To B\"\n"
    );
    let given = of(&text).expect("reads");
    let words: Vec<(&str, usize)> = given
        .roles
        .iter()
        .map(|(role, nodes)| (role.name(), nodes.len()))
        .collect();
    assert_eq!(words, [("receiving", 1), ("sending", 1)]);
    assert_eq!(given.storage.nodes, [(two, 0)]);
    let receive = &given.work[0];
    assert_eq!((receive.able.len(), receive.runs_on.len()), (0, 0));
    assert_eq!(receive.requires, ["firewall-party-z"]);
    let send = &given.work[1];
    assert_eq!(send.runs_on, std::slice::from_ref(&one));
    assert_eq!(given.sends[0].leaves_by, ["To B"], "named as the Port");
    assert_eq!(given.sends[0].failover, None);
    let none = of(&format!("[nodes.{one}]\n")).expect("reads");
    assert!(none.roles.is_empty() && none.work.is_empty() && none.storage.listed.is_empty());
}
