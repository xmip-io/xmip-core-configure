use std::assert_matches;

use super::super::tests::declared;
use super::super::{bindings, export, import, import_with_bindings, preprocess};
use crate::fixture::test_cluster;

/// What must never be said: every document here holds it, and no refusal may.
const VALUE: &str = "hunter2";

const DESIGN: &str = r#"
[[xmip_applications]]
name = "Dispatch"
[[xmip_applications.send_ports]]
name = "Deliver"
"#;

/// The node that sends.
fn sending() -> String {
    test_cluster().with_role("sending").name.clone()
}

/// The site: the cluster, and the node that sends.
fn site() -> String {
    format!(
        "[service]\ncluster_name = '{}'\n[nodes.{}]\nroles = 'sending'\n",
        test_cluster().name,
        sending()
    )
}

fn bound(location: &str) -> String {
    format!(
        "{}{DESIGN}\n\
         [[applications]]\nname = 'Dispatch'\n[[applications.send_ports]]\nname = 'Deliver'\n\
         node = '{}'\n{location}\n",
        site(),
        sending()
    )
}

/// What extracting the bindings says of a Location written as `location`.
fn extracted(location: &str) -> Result<String, String> {
    let source = bound(location);
    let package = export(&source, "Dispatch", &declared())?;
    bindings(&source, &package, &declared())
}

#[test]
fn a_setting_its_technology_declares_travels() {
    let profile = extracted("address = 'https://out.example/'\nsettings = { limit = 13 }");
    assert!(profile.expect("declared").contains("limit = 13"));
}

#[test]
fn a_credential_under_any_name_is_refused_by_name_and_never_by_value() {
    for name in [
        "connection_string",
        "passphrase",
        "pwd",
        "account_key",
        "a_name_nobody_foresaw",
    ] {
        let refused = extracted(&format!(
            "address = 'https://out.example/'\nsettings = {{ {name} = '{VALUE}' }}"
        ))
        .expect_err(name);
        assert!(refused.contains(name), "{refused}");
        assert!(refused.contains("test-https"), "{refused}");
        assert!(!refused.contains(VALUE), "{refused}");
    }
}

#[test]
fn a_setting_declared_a_secret_is_refused() {
    let refused = extracted(&format!(
        "address = 'https://out.example/'\nsettings = {{ signer = '{VALUE}' }}"
    ))
    .expect_err("a secret");
    assert_eq!(refused, "Use a Party reference instead of 'signer'");
}

#[test]
fn a_technology_and_a_contract_nothing_declares_cover_no_setting() {
    for location in [
        "address = 'unknown://out/'\nsettings = { limit = 1 }",
        "address = 'https://out.example/'\ncontract = 'c'\ncontract_settings = { limit = 1 }",
        "address = 'https://out.example/'\ncontract_settings = { limit = 1 }",
    ] {
        let refused = extracted(location).expect_err(location);
        assert!(refused.contains("'limit' has no declaration"), "{refused}");
    }
    let held = "address = 'https://out.example/'\ncontract = 'test-contract'\n\
                contract_settings = { reference = 'order.json' }";
    assert_matches!(extracted(held), Ok(_));
}

#[test]
fn an_address_carries_no_user_and_no_parameter_left_undeclared() {
    for address in [
        "https://hunter2@out.example/",
        "https://user:hunter2@out.example/",
        "https://out.example/?sig=hunter2",
        "https://out.example/?limit=1&account_key=hunter2",
        "https://out.example/?limit=1;pwd=hunter2",
        "https://out.example/a;sv=hunter2",
        "https://out.example/?hunter2",
        "https://out.example/?signer=hunter2",
        "unknown://out/?limit=hunter2",
    ] {
        let refused = extracted(&format!("address = '{address}'")).expect_err(address);
        assert!(refused.contains("Review the address"), "{refused}");
        assert!(!refused.contains(VALUE), "{refused}");
    }
    for address in [
        "https://out.example/a@b/?limit=1",
        "file:///var/xmip/out",
        "C:/xmip/out",
        "https://out.example/a;b",
    ] {
        assert_matches!(extracted(&format!("address = '{address}'")), Ok(_));
    }
    let nested = "address = 'https://out.example/'\n\
                  settings = { callback = 'https://user:hunter2@back.example/' }";
    let refused = extracted(nested).expect_err("a setting's address");
    assert!(refused.contains("'callback'") && !refused.contains(VALUE));
}

#[test]
fn a_location_by_its_partys_connection_is_held_to_that_endpoints_transport() {
    let party = r#"
[[parties]]
name = "ERP"
id = "01a1577b-4402-7ccf-8dbc-c2e0d7ec5189"
identities = [{ mechanism = "password", purpose = "send", value = "x", secret = "erp" }]
[[parties.connections]]
name = "Main"
direction = "outgoing"
transport = "https"
address = "https://erp.example/"
secret = "erp"
"#;
    let source = |setting: &str| {
        let location = format!("party = 'ERP'\nconnection = 'Main'\nsettings = {{ {setting} }}");
        format!("{}{party}", bound(&location))
    };
    let sound = source("limit = 1");
    let package = export(&sound, "Dispatch", &declared()).expect("package");
    assert_matches!(bindings(&sound, &package, &declared()), Ok(_));
    let refused = bindings(&source("pwd = 'hunter2'"), &package, &declared()).expect_err("pwd");
    assert!(refused.contains("test-https"), "{refused}");
}

#[test]
fn a_units_settings_are_held_to_its_modules_declaration() {
    let design = |setting: &str| {
        format!(
            "{DESIGN}[[xmip_applications.demotions]]\nname = 'Number'\nmodule = '{}'\n\
             unit = 'Demote'\nsettings = {{ property = 'x', {setting} }}\n",
            crate::standard::MODULE
        )
    };
    let standard = crate::standard::configuration();
    let units: Vec<_> = standard
        .manifest
        .units
        .iter()
        .map(|unit| &unit.name)
        .collect();
    assert!(units.iter().any(|name| *name == "Demote"), "{units:?}");
    assert_matches!(
        export(&design("language = 'xpath'"), "Dispatch", &declared()),
        Ok(_)
    );
    let refused =
        export(&design("passphrase = 'hunter2'"), "Dispatch", &declared()).expect_err("undeclared");
    assert!(refused.contains("'passphrase' is none"), "{refused}");
    assert!(!refused.contains(VALUE), "{refused}");
}

#[test]
fn an_import_holds_the_package_and_the_profile_it_is_given() {
    let target = site();
    let package = export(DESIGN, "Dispatch", &declared()).expect("package");
    let profile = format!(
        "[[applications]]\nname = 'Dispatch'\n[[applications.send_ports]]\n\
         name = 'Deliver'\nnode = '{}'\naddress = 'https://out.example/'\n\
         settings = {{ account_key = 'hunter2' }}\n",
        sending()
    );
    let refused = import_with_bindings(&target, &package, &profile, &declared())
        .expect_err("an undeclared setting");
    assert!(refused.contains("account_key") && !refused.contains(VALUE));
    let tampered = format!("{package}\n[xmip_applications.extra]\npwd = 'hunter2'\n");
    let refused = import(&target, &tampered, &declared()).expect_err("a reserved field");
    assert!(
        refused.contains("'pwd'") && !refused.contains(VALUE),
        "{refused}"
    );
}

#[test]
fn a_document_that_does_not_read_is_refused_by_its_line_alone() {
    let source = bound("address = 'https://out.example/'\nstrange = 'hunter2'");
    let package = export(DESIGN, "Dispatch", &declared()).expect("package");
    let refused = bindings(&source, &package, &declared()).expect_err("an unknown field");
    assert!(
        refused.contains("Line ") && refused.contains("strange"),
        "{refused}"
    );
    assert!(!refused.contains(VALUE), "{refused}");
}

#[test]
fn a_site_value_is_held_where_it_is_written_and_the_rest_left_as_it_is() {
    let site = "[variables]\nx = 'hunter2'\nout = 'https://out.example/?sig=hunter2'\n";
    let name = sending();
    let node = format!("[nodes.{name}]\n[[nodes.{name}.send_locations]]\nname = 'o'\n");
    for written in [
        "address = 'https://o/'\nsettings = { pwd = { variable = 'x' } }",
        "address = { variable = 'out' }",
    ] {
        let refused =
            preprocess(&format!("{node}{written}"), site, &declared()).expect_err("a credential");
        assert!(!refused.contains(VALUE), "{refused}");
    }
    let own =
        format!("{node}address = 'https://o/'\nsecret = 'party-x.out'\nsettings = {{ z = 1 }}");
    assert_matches!(preprocess(&own, site, &declared()), Ok(_));
}
