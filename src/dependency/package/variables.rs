//! Resolve typed references inside bindings only, never by rewriting TOML text.

use serde::Deserialize;
use toml::{Table, Value};

use super::{import_with_bindings, profile, write};
use crate::Declarations;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SiteValues {
    variables: Table,
}

/// Stage the same design and binding definitions with the selected site's
/// values. A reference occupies a whole TOML value. No host variables,
/// files, commands or Secret stores are consulted.
///
/// # Errors
/// Refuse unbound references, embedded credentials and invalid bindings.
pub fn import_with_variables(
    target: &str,
    package: &str,
    bindings: &str,
    site: &str,
    declared: &Declarations,
) -> Result<String, String> {
    let values = site_values(site)?;
    let mut profile: Value =
        toml::from_str(bindings).map_err(|_error| "Invalid binding profile TOML".to_owned())?;
    let applications = profile
        .get_mut("applications")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| "Expected [[applications]] in the binding profile".to_owned())?;
    for application in applications {
        for kind in ["receive_locations", "send_ports", "work_processes"] {
            if let Some(entries) = application.get_mut(kind).and_then(Value::as_array_mut) {
                for entry in entries {
                    for field in ["node", "address", "start", "settings", "contract_settings"] {
                        if let Some(value) = entry.get_mut(field) {
                            resolve(value, &values)?;
                        }
                    }
                }
            }
        }
    }
    // A type error should identify the binding problem without echoing
    // site values to a deployment log. The import holds the resolved
    // settings and addresses to their declarations.
    let resolved = write(&profile)?;
    profile::validate_shape(&resolved)?;
    import_with_bindings(target, package, &resolved, declared)
}

fn resolve(value: &mut Value, variables: &Table) -> Result<(), String> {
    match value {
        Value::Table(table) if table.contains_key("variable") => {
            let name = table
                .get("variable")
                .and_then(Value::as_str)
                .filter(|name| !name.trim().is_empty() && table.len() == 1)
                .ok_or_else(|| "A binding variable needs a name and no other fields".to_owned())?;
            *value = scalar(variables, name)?.clone();
        }
        Value::Table(table) => {
            for (_, child) in table.iter_mut() {
                resolve(child, variables)?;
            }
        }
        Value::Array(items) => {
            for item in items {
                resolve(item, variables)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn site_values(site: &str) -> Result<Table, String> {
    toml::from_str::<SiteValues>(site)
        .map(|site| site.variables)
        .map_err(|_error| "Expected a TOML [variables] table in the site file".to_owned())
}

pub(super) fn scalar<'a>(variables: &'a Table, name: &str) -> Result<&'a Value, String> {
    let supplied = variables
        .get(name)
        .ok_or_else(|| format!("Missing binding variable '{name}'"))?;
    if !matches!(
        supplied,
        Value::String(_) | Value::Integer(_) | Value::Boolean(_) | Value::Float(_)
    ) {
        return Err(format!(
            "Expected a scalar value for binding variable '{name}'"
        ));
    }
    Ok(supplied)
}
