use super::*;
use crate::fixture::test_cluster;
use crate::section;

/// The Reference Environment: every Application connected, each Receive
/// Location at its Receive Port and on a node, each Subscription to what it
/// routes to, each Send Port to its Send Locations, and no gap.
#[test]
fn the_reference_environment_is_connected_with_no_gap() {
    let cluster = test_cluster();
    let connected = of(&cluster.text).expect("reads");
    let designed = section::applications(&cluster.text).expect("reads");
    assert_eq!(connected.len(), designed.len());
    for (one, application) in connected.iter().zip(&designed) {
        assert_eq!(one.application, application.name);
        assert_eq!(one.gaps, [], "{}", one.application);
        for location in &application.receive_locations {
            let from = Thing::ReceiveLocation(location.name.clone());
            let reaches: Vec<&Thing> = one
                .links
                .iter()
                .filter(|(at, _)| *at == from)
                .map(|(_, to)| to)
                .collect();
            assert!(reaches.iter().any(|to| matches!(to, Thing::ReceivePort(_))));
            assert!(reaches.iter().any(|to| matches!(to, Thing::Node(_))));
        }
        for subscription in &application.subscriptions {
            let from = Thing::Subscription(subscription.id.clone());
            assert!(one.links.iter().any(|(at, _)| *at == from));
        }
        assert!(one.things.contains(&Thing::SendLocation(
            application.send_ports[0].leaves_by()[0].clone()
        )));
    }
}

/// Every gap the file can say, each found: a design its node refuses, work
/// no node takes, a Send Port and a Work Process nothing routes to, a
/// module a node is not given and a Party that presents nothing.
#[test]
fn every_gap_the_file_says_is_found() {
    let cluster = test_cluster();
    let [one, two] = [0, 1].map(|place| cluster.node(place).name.clone());
    let text = format!(
        "[service]\nshort_name = \"{}\"\n\
         [nodes.{one}]\nroles = \"receiving, sending\"\n\
         [nodes.{two}]\nroles = \"work-processing\"\n\
         [[parties]]\nname = \"Party-Q\"\nidentities = []\n\
         [[xmip_applications]]\nname = \"Orders\"\n\
         [[xmip_applications.receive_ports]]\nname = \"In\"\n\
         [[xmip_applications.receive_locations]]\nname = \"From A\"\nreceive_port = \"In\"\n\
         depth = \"light\"\nrequires = [\"firewall-party-z\"]\n\
         [[xmip_applications.work_processes]]\nname = \"Confirm\"\nmodule = \"confirming\"\n\
         [[xmip_applications.send_ports]]\nname = \"To B\"\nparty = \"Party-Q\"\n\
         [[xmip_applications.send_ports]]\nname = \"Unused\"\n\
         [[xmip_applications.subscriptions]]\nid = \"b\"\n\
         destination = {{ send-port = \"To B\" }}\nfilter = 'message.MessageType == \"B\"'\n\
         [[xmip_applications.subscriptions]]\nid = \"c\"\n\
         destination = {{ send-port = \"To C\" }}\nfilter = 'message.MessageType == \"C\"'\n",
        cluster.name
    );
    let connected = of(&text).expect("reads");
    let gaps = &connected[0].gaps;
    assert!(
        gaps.iter()
            .any(|gap| matches!(gap, Gap::Unsound(said) if said.contains("'To C'"))),
        "{gaps:?}"
    );
    assert!(gaps.contains(&Gap::Unfed(Thing::SendPort("Unused".to_string()))));
    assert!(gaps.contains(&Gap::Unfed(Thing::WorkProcess("Confirm".to_string()))));
    assert!(gaps.contains(&Gap::NoModule {
        work_process: "Confirm".to_string(),
        module: "confirming".to_string(),
        unit: None,
        node: two,
    }));
    assert!(gaps.contains(&Gap::NoParty {
        thing: Thing::SendPort("To B".to_string()),
        party: "Party-Q".to_string(),
        why: "which holds no identity for send",
    }));
    let untaken = gaps.iter().find_map(|gap| match gap {
        Gap::Untaken { thing, refused } => Some((thing, refused)),
        _ => None,
    });
    let (thing, refused) = untaken.expect("no node takes it");
    assert_eq!(thing.said(), "the Receive Location 'From A'");
    assert!(refused.contains("firewall-party-z"), "{refused}");
}
