//! Resolve the two receive levels once from the Application design.

use super::{DesignedReceiveLocation, DesignedReceivePort, LocationSettings};
use crate::XmipApplication;
use crate::step::Attached;

/// One receive level. Settings and validation belong to this Contract alone.
#[derive(Debug)]
pub struct Level<'a> {
    pub name: &'a str,
    pub contract: Option<&'a str>,
    pub settings: &'a LocationSettings,
    pub validate: bool,
    pub steps: Attached<'a>,
}

macro_rules! level {
    ($item:expr) => {
        Level {
            name: &$item.name,
            contract: $item.contract.as_deref(),
            settings: &$item.contract_settings,
            validate: $item.contract.is_some() && $item.validate.unwrap_or(true),
            steps: $item.attached(),
        }
    };
}

impl XmipApplication {
    /// The external format first, followed by the shared format.
    /// An unknown Location or missing parent gives no usable chain.
    #[must_use]
    pub fn receive_levels(&self, name: &str) -> Option<[Level<'_>; 2]> {
        let location = self.receive_locations.iter().find(|l| l.name == name)?;
        let parent = location.receive_port.as_deref()?;
        let port = self.receive_ports.iter().find(|p| p.name == parent)?;
        Some([level!(location), level!(port)])
    }
}

fn levels<'a>(
    ports: &'a [DesignedReceivePort],
    locations: &'a [DesignedReceiveLocation],
) -> impl Iterator<Item = (&'static str, Level<'a>, Option<bool>)> {
    let external = locations
        .iter()
        .map(|l| ("Receive Location", level!(l), l.validate));
    external.chain(
        ports
            .iter()
            .map(|p| ("Receive Port", level!(p), p.validate)),
    )
}

pub(super) fn check(
    application: &str,
    ports: &[DesignedReceivePort],
    locations: &[DesignedReceiveLocation],
    problems: &mut Vec<String>,
) {
    for (kind, level, validate) in levels(ports, locations) {
        let name = level.name;
        match level.contract {
            Some(contract) if contract.trim().is_empty() => problems.push(format!(
                "the {kind} '{name}' of '{application}' names an empty Contract"
            )),
            None if validate.is_some() || !level.settings.is_empty() => problems.push(format!(
                "the {kind} '{name}' of '{application}' needs a contract for validate or +                 contract_settings"
            )),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{parse_application, parse_toml, step};

    const DESIGN: &str = r#"
name = "Shop"
[[receive_ports]]
name = "Orders"
contract = "shared"
contract_settings = { reference = "order.json" }
promote = "OrderNumber"
demote = "WriteParty"
[[receive_locations]]
name = "Partner"
receive_port = "Orders"
depth = "light"
contract = "external"
validate = false
transform = "ToOrder"
"#;

    #[test]
    fn both_contracts_and_steps_reach_the_node_for_binding() {
        let app = parse_application(DESIGN).expect("design");
        assert!(app.problems().is_empty(), "{:?}", app.problems());
        let [external, shared] = app.receive_levels("Partner").expect("chain");
        assert_eq!(external.contract, Some("external"));
        assert!(!external.validate && external.settings.is_empty());
        assert_eq!(external.steps.transform, Some("ToOrder"));
        assert_eq!(shared.contract, Some("shared"));
        assert!(shared.validate && !shared.settings.is_empty());
        assert_eq!(shared.steps.promote, Some("OrderNumber"));
        assert_eq!(shared.steps.demote, Some("WriteParty"));
        assert!(app.receive_levels("unknown").is_none());
        let doc = parse_toml("[service]\nname='n'\ncluster_name='c'\nnode_name='d'").expect("node");
        let errors = step::unrun(&doc, &[app]);
        assert_eq!(errors, [] as [String; 0]);
    }

    #[test]
    fn settings_require_their_own_contract() {
        for line in ["contract = \"external\"", "contract = \"shared\""] {
            let app = parse_application(&DESIGN.replace(line, "")).expect("design");
            assert!(
                app.problems()
                    .iter()
                    .any(|e| e.contains("needs a contract"))
            );
        }
    }
}
