use xcore::IdentityClass;
use xcore::mechanism::stand_in;

use super::*;
use crate::fixture::test_cluster;

fn linked() -> Vec<Mechanism> {
    vec![
        stand_in::mutual_tls(),
        stand_in::api_key(),
        stand_in::ssh_key(),
    ]
}

/// The Reference Environment binds none of its work by hand, so every
/// Receive Location and Send Port is placed and its context unread, on
/// the node the placement puts it; a Work Process holds none.
#[test]
fn work_placed_is_unread_where_it_runs() {
    let cluster = test_cluster();
    let residences = of(&cluster.text, &linked()).expect("reads");
    let nodes: Vec<&str> = residences.iter().map(|one| one.node.as_str()).collect();
    let declared = cluster::nodes(&cluster.text).expect("reads");
    assert_eq!(nodes, declared);
    let runs = runs(&cluster.text).expect("reads");
    for residence in &residences {
        assert!(residence.residency.contexts().is_empty(), "{residence:?}");
        let placed = runs
            .on(&residence.node)
            .filter(|one| one.placement.placed != Placed::Process)
            .count();
        assert_eq!(residence.unread.len(), placed, "{}", residence.node);
        assert!(residence.unread.iter().all(|one| one.why == Why::Placed));
    }
}

/// Work bound by hand: two Receive Locations accepting under one context
/// and a third under another on one node, which clause 3 finds sharing its
/// Host Service; on a second, a Send Port presenting a Party's identity, one
/// presenting Xmip's own certificate, one its own secret and a Receive
/// Location accepting under a mechanism nothing links.
#[test]
fn bound_work_operates_under_the_contexts_its_binding_says() {
    let cluster = test_cluster();
    let [one, two] = [0, 1].map(|place| cluster.node(place).name.clone());
    let receive = |name: &str, node: &str, mechanism: &str, secret: &str| {
        format!(
            "[[applications.receive_locations]]\nname = \"{name}\"\nnode = \"{node}\"\n\
             address = \"/in/{name}\"\nsecret = \"{secret}\"\n\
             accept = {{ mechanism = [\"{mechanism}\"] }}\n"
        )
    };
    let send = |name: &str, holder: &str| {
        format!(
            "[[applications.send_ports]]\nname = \"{name}\"\nnode = \"{two}\"\n\
             address = \"/out/{name}\"\n{holder}"
        )
    };
    let text = format!(
        "[nodes.{one}]\nroles = \"receiving\"\n[nodes.{two}]\nroles = \"receiving, sending\"\n\
         [[parties]]\nname = \"Party-P\"\nidentities = [\n  {{ mechanism = \"ssh-key\", \
         purpose = \"send\", value = \"xmip\", secret = \"p.ssh\" }},\n]\n\
         [[xmip_applications]]\nname = \"Orders\"\n\
         [[xmip_applications.send_ports]]\nname = \"To P\"\n\
         [[xmip_applications.send_ports]]\nname = \"To X\"\n\
         [[xmip_applications.send_ports]]\nname = \"To S\"\n\
         [[applications]]\nname = \"Orders\"\n{}{}{}{}{}{}{}",
        receive("From A", &one, "mutual-tls", "rx.tls"),
        receive("From B", &one, "api-key", "rx.key"),
        receive("From C", &one, "mutual-tls", "rx.tls"),
        receive("From D", &two, "passkey", "rx.pass"),
        send("To P", "party = \"Party-P\"\n"),
        send("To X", ""),
        send("To S", "secret = \"s.own\"\n"),
    );
    let shared = text.replace("purpose = \"send\"", "purpose = \"both\"");
    let residences = of(&text, &linked()).expect("reads");
    let also = of(&shared, &linked()).expect("both is valid for send");
    let contexts = also[1].residency.contexts();
    assert!(
        contexts
            .iter()
            .any(|(context, _)| context.fact("secret") == Some("p.ssh"))
    );
    let first = &residences[0].residency;
    let contexts = first.contexts();
    assert_eq!(contexts.len(), 2, "{contexts:?}");
    assert_eq!(contexts[0].0.mechanism(), "mutual-tls");
    assert_eq!(contexts[0].0.fact("secret"), Some("rx.tls"));
    assert_eq!(contexts[0].1.len(), 2, "From A and From C share it");
    assert_eq!(first.sharing().len(), 1, "clause 3");
    assert_eq!(first.high_assurance_beside_others().len(), 1, "clause 4");
    assert!(residences[0].unread.is_empty(), "every mechanism read");

    let second = &residences[1];
    let contexts = second.residency.contexts();
    assert_eq!(contexts.len(), 2, "{contexts:?}");
    let party = &contexts[0].0;
    assert_eq!(
        (party.mechanism(), party.fact("party"), party.fact("secret")),
        ("ssh-key", Some("Party-P"), Some("p.ssh"))
    );
    let own = &contexts[1].0;
    assert_eq!(own.class(), IdentityClass::HighAssurance);
    assert_eq!(own.fact("certificate"), Some(OWN));
    let unread: Vec<&str> = second.unread.iter().map(|one| one.work.as_str()).collect();
    assert_eq!(
        unread,
        [
            "the Receive Location 'From D' of 'Orders'",
            "the Send Port 'To S' of 'Orders'"
        ]
    );
    assert_eq!(second.unread[0].why, Why::Unlinked("passkey".to_string()));
    assert_eq!(second.unread[1].why, Why::Own("s.own".to_string()));
    assert!(second.unread[1].why.said().contains("'s.own'"));
}
