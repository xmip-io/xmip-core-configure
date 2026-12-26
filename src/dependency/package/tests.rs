use super::*;
use xcore::settings::{Applies, Kind, Presence, Setting, Settings};

const fn setting(name: &'static str, kind: Kind) -> Setting {
    Setting {
        name,
        kind,
        presence: Presence::Optional,
        meaning: "A test technology's setting.",
        applies: Applies::Both,
    }
}

const ANY: Kind = Kind::Integer {
    minimum: 0,
    maximum: i64::MAX,
};

static HTTPS: Settings = Settings {
    technology: "test-https",
    settings: &[
        setting("limit", ANY),
        setting("signer", Kind::Secret),
        setting("callback", Kind::Address),
    ],
};

static FILE: Settings = Settings {
    technology: "test-file",
    settings: &[setting("attempts", ANY), setting("list", Kind::Table)],
};

static CONTRACT: Settings = Settings {
    technology: "test-contract",
    settings: &[setting("reference", Kind::Text)],
};

/// What the caller carries in these tests: two transports and a contract.
pub(super) fn declared() -> Declarations {
    BTreeMap::from([
        ("https", &HTTPS),
        ("file", &FILE),
        ("test-contract", &CONTRACT),
    ])
}

const DESIGN: &str = r#"
[[correlations]]
name = "orders"
keys = ["journey:origin"]
[[xmip_applications]]
name = "Orders"
depends_on = ["Shared"]
[[xmip_applications.receive_ports]]
name = "In"
correlation = "orders"
[[xmip_applications]]
name = "Returns"
parent_integration = "Orders"
depends_on = ["Shared"]
[[xmip_applications]]
name = "Shared"
[[xmip_applications]]
name = "Unrelated"
"#;

#[test]
fn shared_designs_travel_once_and_reimport_is_empty() {
    let source = format!("site = 'private'\n{DESIGN}");
    let text = export(&source, "Orders", &declared()).expect("export");
    assert!(!text.contains("private"));
    assert!(!text.contains("Unrelated"));
    let target = "# preserve the site's settings\nsite = 'target'\n";
    let candidate = import(target, &text, &declared()).expect("import");
    assert!(candidate.starts_with(target));
    assert_eq!(crate::applications(&candidate).expect("designs").len(), 3);
    assert_eq!(
        import(&candidate, &text, &declared()).expect("repeat"),
        candidate
    );
    assert!(import(&candidate.replace("In", "Changed"), &text, &declared()).is_err());
    assert!(
        import(
            &candidate.replace("journey:origin", "changed"),
            &text,
            &declared()
        )
        .is_err()
    );
}

#[test]
fn incomplete_and_cyclic_packages_are_refused() {
    assert!(export(DESIGN, "unknown", &declared()).is_err());
    let missing = DESIGN.replace("name = \"Shared\"", "name = \"Other\"");
    assert!(export(&missing, "Orders", &declared()).is_err());
    let cycle = DESIGN.replace(
        "name = \"Shared\"",
        "name = \"Shared\"\ndepends_on = ['Orders']",
    );
    assert!(export(&cycle, "Orders", &declared()).is_err());
}

#[test]
fn reference_environment_round_trip_preserves_bindings() {
    let cluster = crate::fixture::test_cluster();
    for design in crate::applications(&cluster.text).expect("designs") {
        let text = export(&cluster.text, &design.name, &declared()).expect("export");
        assert_eq!(
            import(&cluster.text, &text, &declared()).expect("stage"),
            cluster.text
        );
        assert!(!text.contains("[nodes."));
        assert!(!text.contains("[[parties]]"));
    }
}

#[test]
fn promotion_reuses_target_party_and_can_change_the_binding() {
    let design = r#"
[[xmip_applications]]
name = "Billing"
[[xmip_applications.receive_ports]]
name = "Orders"
[[xmip_applications.receive_locations]]
name = "Receive orders"
receive_port = "Orders"
[[xmip_applications.send_ports]]
name = "Invoices"
party = "ERP"
"#;
    let cluster = crate::fixture::test_cluster();
    let node = &cluster.node(0).name;
    let profile = r#"
[[applications]]
name = "Billing"
[[applications.receive_locations]]
name = "Receive orders"
node = "<node>"
address = "https://dev.example/orders"
accept = {party = ["ERP"]}
[[applications.send_ports]]
name = "Invoices"
node = "<node>"
address = "https://dev.example/invoices"
party = "ERP"
"#
    .replace("<node>", node);
    let parties = r#"
[[parties]]
name = "ERP"
id = "01a1577b-4402-7ccf-8dbc-c2e0d7ec5189"
identities = [
    {mechanism="mutual-tls",purpose="send",value="CN=erp",secret="dev.key"},
    {mechanism="mutual-tls",purpose="receive",value="CN=sender"},
]
"#;
    let source = format!("{design}{parties}{profile}");
    let text = export(&source, "Billing", &declared()).expect("package");
    let site = bindings(&source, &text, &declared()).expect("profile");
    for portable in [&text, &site] {
        assert!(!portable.contains("dev.key"));
        assert!(!portable.contains("CN=erp"));
        assert!(portable.contains("ERP"));
    }
    let target = format!(
        "[service]\ncluster_name='{}'\n[nodes.{node}]\nroles='receiving,sending'\n{parties}",
        cluster.name
    )
    .replace("dev.key", "prod.key");
    let prod = site.replace("dev.example", "prod.example");
    let result = import_with_bindings(&target, &text, &prod, &declared()).expect("production");
    assert!(result.contains("prod.example"));
    assert_eq!(result.matches("prod.key").count(), 1);
    assert!(!result.contains("dev.example"));
    assert!(import_with_bindings(&result, &text, &site, &declared()).is_err());
    assert!(
        import_with_bindings(
            &target.replace("send\"", "receive\""),
            &text,
            &prod,
            &declared()
        )
        .is_err()
    );
    let outbound = target.replace("receive\"", "send\"");
    assert!(import_with_bindings(&outbound, &text, &prod, &declared()).is_err());
    let wrong_source = source.replace("receive\"", "send\"");
    assert!(export(&wrong_source, "Billing", &declared()).is_err());
    assert!(result.contains("Receive orders"));
    let direct = format!("{source}\nsecret='private.key'\n");
    assert!(bindings(&direct, &text, &declared()).is_err());
}

#[test]
fn report_all_design_differences_without_overwriting() {
    let text = export(DESIGN, "Orders", &declared()).expect("export");
    let changed = DESIGN
        .replace("journey:origin", "changed")
        .replace("In\"", "New\"");
    let report = import(&changed, &text, &declared()).expect_err("conflicting changes");
    assert!(report.contains("receive_ports changed"), "{report}");
    assert!(report.contains("keys changed"), "{report}");
}

#[test]
fn incompatible_module_versions_are_reported() {
    let cluster = crate::fixture::test_cluster();
    let mut checked = false;
    for design in crate::applications(&cluster.text).expect("designs") {
        let text = export(&cluster.text, &design.name, &declared()).expect("package");
        let mut package: Package = read(&text).expect("package");
        if let Some((name, versions)) = package.modules.iter_mut().next() {
            let name = name.clone();
            *versions = Names::from(["99.0.0".to_owned()]);
            let changed = write(&package).expect("changed package");
            let report = import(&cluster.text, &changed, &declared()).expect_err("conflict");
            assert!(
                report.contains(&name) && report.contains("99.0.0"),
                "{report}"
            );
            checked = true;
        }
    }
    assert!(checked);
}

#[test]
fn one_binding_profile_resolves_each_sites_typed_values() {
    let design = r#"
[[xmip_applications]]
name = "Dispatch"
[[xmip_applications.send_ports]]
name = "Deliver"
"#;
    let profile = r#"
[[applications]]
name = "Dispatch"
[[applications.send_ports]]
name = "Deliver"
node = {variable = "sender"}
address = {variable = "destination"}
start = {variable = "enabled"}
settings = {limit = {variable = "limit"}}
"#;
    let package = export(design, "Dispatch", &declared()).expect("export");
    let cluster = crate::fixture::test_cluster();
    let (name, node) = (&cluster.name, &cluster.with_role("sending").name);
    let site = format!("[service]\ncluster_name='{name}'\n[nodes.{node}]\nroles='sending'\n");
    let values = format!(
        "[variables]\nsender = \"{node}\"\ndestination = \"https://test.example/\"\n\
         enabled = false\nlimit = 13\n"
    );
    let stage = |values: &str| import_with_variables(&site, &package, profile, values, &declared());
    let test = stage(&values).expect("test");
    let prod = stage(&values.replace("test.example", "prod.example")).expect("production");
    assert!(test.contains("test.example") && !prod.contains("test.example"));
    assert!(prod.contains("prod.example"));
    assert!(prod.contains("limit = 13"));
    assert!(prod.contains("start = false"));
    assert!(!prod.contains("[variables]"));
    assert!(stage(&values.replace("limit =", "other =")).is_err());
    assert!(stage(&values.replace("false", "'false'")).is_err());
    assert!(stage(&values.replace("test.example", "user:password@test.example")).is_err());
    let unsafe_binding = profile.replace("limit =", "password =");
    assert!(import_with_variables(&site, &package, &unsafe_binding, &values, &declared()).is_err());
}

#[test]
fn a_source_label_travels_without_credentials_and_requires_a_target_party() {
    let source = r#"
[[xmip_applications]]
name = "Billing"
[[xmip_applications.receive_ports]]
name = "Orders"
from_party = "Supplier"
[[xmip_applications.receive_locations]]
name = "Drop"
receive_port = "Orders"
"#;
    let package = export(source, "Billing", &declared()).expect("export");
    assert!(package.contains("from_party"));
    let refusal = import("", &package, &declared()).expect_err("missing source");
    assert!(refusal.contains("Supplier"), "{refusal}");
}
