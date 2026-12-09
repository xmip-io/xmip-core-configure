use std::assert_matches;

use super::*;

/// The Send Location `name`, its keys `more` beside its address.
fn location(name: &str, more: &str) -> ConfiguredLocation {
    toml::from_str(&format!(
        "name = \"{name}\"\naddress = \"sftp://h/in\"\n{more}"
    ))
    .expect("a Location")
}

/// The Send Port `name`, leaving by the Send Locations `by`, naming
/// `party` where given.
fn port(name: &str, by: &[&str], party: Option<&str>) -> DesignedSendPort {
    let party = party.map_or_else(String::new, |party| format!("party = \"{party}\"\n"));
    toml::from_str(&format!(
        "name = \"{name}\"\nsend_locations = {by:?}\n{party}"
    ))
    .expect("a Send Port")
}

/// The Send Port Group `name` of the Send Ports `ports`, naming `party`
/// where given.
fn group(name: &str, ports: &[&str], party: Option<&str>) -> SendPortGroup {
    let party = party.map_or_else(String::new, |party| format!("party = \"{party}\"\n"));
    toml::from_str(&format!(
        "name = \"{name}\"\nsend_ports = {ports:?}\n{party}"
    ))
    .expect("a Send Port Group")
}

#[test]
fn the_location_is_found_before_its_port_its_port_before_its_group_then_xmips_own() {
    let ports = [port("Billing", &["Out"], Some("by-port"))];
    let groups = [group("Everyone", &["Billing"], Some("by-group"))];

    let named = location("Out", "party = \"by-location\"\n");
    let found = presents(&named, &ports, &groups).expect("resolves");
    assert_eq!(found.holder, Holder::Party("by-location".to_string()));
    assert_eq!(
        (found.level, found.at.as_str()),
        (SendLevel::Location, "Out")
    );

    let own = location("Out", "secret = \"out.sftp\"\n");
    let found = presents(&own, &ports, &groups).expect("resolves");
    assert_eq!(found.holder, Holder::Own("out.sftp".to_string()));
    assert_eq!(
        found.level,
        SendLevel::Location,
        "its own secret is found first"
    );

    let plain = location("Out", "");
    let found = presents(&plain, &ports, &groups).expect("resolves");
    assert_eq!(found.holder, Holder::Party("by-port".to_string()));
    assert_eq!(
        (found.level, found.at.as_str()),
        (SendLevel::Port, "Billing")
    );

    let unnamed = [port("Billing", &["Out"], None)];
    let found = presents(&plain, &unnamed, &groups).expect("resolves");
    assert_eq!(found.holder, Holder::Party("by-group".to_string()));
    assert_eq!(
        (found.level, found.at.as_str()),
        (SendLevel::Group, "Everyone")
    );
    assert_eq!(
        found.to_string(),
        "the Party 'by-group', named on the Send Port Group 'Everyone'"
    );

    let found = presents(&plain, &unnamed, &[]).expect("resolves");
    assert_eq!(found.holder, Holder::Xmip);
    assert_eq!((found.level, found.at.as_str()), (SendLevel::Process, ""));
    assert_eq!(
        found.to_string(),
        "Xmip's own certificate, from the Xmip Sending Process"
    );
}

#[test]
fn a_bound_send_port_is_the_location_named_as_it() {
    let bound = [port("Out", &[], Some("by-port"))];
    let found = presents(&location("Out", ""), &bound, &[]).expect("resolves");
    assert_eq!(found.level, SendLevel::Port);
    let elsewhere = presents(&location("Other", ""), &bound, &[]).expect("resolves");
    assert_eq!(elsewhere.holder, Holder::Xmip, "no Port leaves by it");
}

#[test]
fn a_location_naming_both_or_reached_through_levels_that_disagree_is_refused_in_words() {
    let both = location("Out", "secret = \"s\"\nparty = \"p\"\n");
    let said = presents(&both, &[], &[]).expect_err("both");
    assert!(
        said.contains("names its own secret 's' and the Party 'p'"),
        "{said}"
    );

    let ports = [
        port("Billing", &["Out"], Some("party-x")),
        port("Ledger", &["Out"], None),
    ];
    let said = presents(&location("Out", ""), &ports, &[]).expect_err("disagree");
    assert!(
        said.contains("'Billing' names 'party-x', 'Ledger' names none"),
        "{said}"
    );
    let decided = presents(&location("Out", "party = \"p\"\n"), &ports, &[]);
    assert_matches!(decided, Ok(_), "the Location decides before its Ports");

    let agreeing = [
        port("Billing", &["Out"], None),
        port("Ledger", &["Out"], None),
    ];
    let groups = [group("Everyone", &["Billing"], Some("party-x"))];
    let said = presents(&location("Out", ""), &agreeing, &groups).expect_err("one in none");
    assert!(
        said.contains("a Send Port in no Send Port Group names none"),
        "{said}"
    );
}

#[test]
fn a_party_named_that_is_not_declared_or_holds_nothing_to_send_and_a_receive_naming_one() {
    let id = || crate::party::mint().to_string();
    let text = format!(
        "[service]\nname = \"n\"\ncluster_name = \"c\"\nnode_name = \"d\"\n\n\
         [[parties]]\nid = \"{}\"\nname = \"receiving\"\nidentities = [\
         {{ mechanism = \"mutual-tls\", purpose = \"receive\", value = \"CN=r\" }}]\n\n\
         [[receive_locations]]\nname = \"In\"\naddress = \"/in\"\nparty = \"receiving\"\n\n\
         [[send_locations]]\nname = \"Out\"\naddress = \"sftp://h/in\"\nparty = \"absent\"\n\n\
         [[send_locations]]\nname = \"Back\"\naddress = \"sftp://h/back\"\n\
         party = \"receiving\"\n",
        id()
    );
    let document = crate::parse_toml(&text).expect("reads");
    let said = problems(&document, &Bound::default()).join("\n");
    assert!(
        said.contains("the Receive Location 'In' names the Party 'receiving' to present"),
        "{said}"
    );
    assert!(
        said.contains("the Send Location 'Out' names the Party 'absent', which [[parties]]"),
        "{said}"
    );
    assert!(
        said.contains("'Back' names the Party 'receiving', which holds no identity for send"),
        "{said}"
    );
    let refused = crate::bind(&document, &[]).expect_err("refused as it binds");
    assert!(
        refused.iter().any(|why| why.contains("'absent'")),
        "{refused:?}"
    );
}

#[test]
fn a_send_location_delivers_to_the_party_a_level_names_past_its_own_secret() {
    let ports = [
        port("Own", &[], Some("by-port")),
        port("Plain", &[], Some("by-port")),
    ];
    for location in [location("Own", "secret = \"own\"\n"), location("Plain", "")] {
        let named = (location.name.as_str(), location.party.as_deref());
        assert_eq!(
            delivers_to(named, &ports, &[]).as_deref(),
            Some("by-port"),
            "{}",
            location.name
        );
    }
    let groups = [group("Everyone", &["Billing"], Some("by-group"))];
    let unnamed = [port("Billing", &["Out"], None)];
    assert_eq!(
        delivers_to(("Out", None), &unnamed, &groups).as_deref(),
        Some("by-group")
    );
    assert_eq!(delivers_to(("Out", None), &unnamed, &[]), None);
    assert_eq!(
        delivers_to(("Out", Some("own")), &unnamed, &groups).as_deref(),
        Some("own"),
        "the Location's own first"
    );
    let applications = crate::applications(
        "[[xmip_applications]]\nname = \"Orders\"\n\n\
         [[xmip_applications.send_ports]]\nname = \"Billing\"\nsend_locations = [\"Out\"]\n\n\
         [[xmip_applications.send_ports]]\nname = \"Ledger\"\nparty = \"by-port\"\n\n\
         [[xmip_applications.send_port_groups]]\nname = \"Everyone\"\n\
         send_ports = [\"Billing\"]\nparty = \"by-group\"\n",
    )
    .expect("the Application reads");
    assert_eq!(
        ports_delivering(&applications),
        [
            ("Billing".to_string(), "by-group".to_string()),
            ("Ledger".to_string(), "by-port".to_string()),
        ]
    );
}

#[test]
fn the_holder_and_its_level_are_said_in_one_set_of_words() {
    assert_eq!(Holder::Own("s".to_string()).word(), "own");
    assert_eq!(Holder::Party("p".to_string()).name(), "p");
    assert_eq!(Holder::Xmip.name(), "");
    assert!(LOCATION_PARTY.contains("never both"));
    assert!(PORT_PARTY.contains("Xmip's own certificate"));
}
