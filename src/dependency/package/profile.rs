//! A binding profile is the selected environment's ordinary [[applications]]
//! sections. Keep Party references. Never expand them to identities or secrets.

use super::{Names, Package, read, write};
use crate::{ApplicationBinding, XmipApplication};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    applications: Vec<ApplicationBinding>,
}

#[derive(Deserialize)]
struct Site {
    #[serde(default)]
    applications: Vec<ApplicationBinding>,
}

/// Extract only bindings belonging to the selected Integration package.
///
/// # Errors
/// Invalid input or an embedded credential in an address or settings.
pub fn bindings(source: &str, package: &str) -> Result<String, String> {
    let package: Package = read(package)?;
    let names = package
        .xmip_applications
        .iter()
        .map(|one| one.name().to_owned())
        .collect::<Names>();
    check_site(source, &names)?;
    let site: Site = read(source)?;
    let profile = Profile {
        applications: site
            .applications
            .into_iter()
            .filter(|binding| names.contains(&binding.name))
            .collect(),
    };
    let text = write(&profile)?;
    check_settings(&read::<toml::Value>(&text)?)?;
    Ok(text)
}

pub(super) fn check_settings(value: &toml::Value) -> Result<(), String> {
    match value {
        toml::Value::Table(fields) => {
            for (name, value) in fields {
                let key = name.to_ascii_lowercase().replace(['-', '_'], "");
                if matches!(
                    key.as_str(),
                    "secret"
                        | "password"
                        | "passwd"
                        | "token"
                        | "accesstoken"
                        | "apikey"
                        | "privatekey"
                        | "clientsecret"
                        | "authorization"
                ) {
                    return Err(format!("Use a Party reference instead of '{name}'"));
                }
                if key == "address"
                    && let Some(address) = value.as_str()
                {
                    let host = address.split_once("://").map_or(address, |(_, rest)| rest);
                    if host
                        .split('/')
                        .next()
                        .is_some_and(|host| host.contains('@'))
                        || address
                            .to_ascii_lowercase()
                            .split(['?', '&', ';'])
                            .any(|part| {
                                matches!(
                                    part.split('=').next(),
                                    Some("token" | "password" | "sig" | "key")
                                )
                            })
                    {
                        return Err("Review the address for embedded credentials".into());
                    }
                }
                check_settings(value)?;
            }
        }
        toml::Value::Array(items) => {
            for item in items {
                check_settings(item)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn validate(
    binding: &ApplicationBinding,
    design: &XmipApplication,
    nodes: &Names,
) -> Result<(), String> {
    let node = |name: &str| {
        if nodes.contains(name) {
            Ok(())
        } else {
            Err(format!("Unknown target node '{name}'"))
        }
    };
    for location in &binding.receive_locations {
        node(&location.node)?;
        if !design
            .receive_locations
            .iter()
            .any(|entry| entry.name == location.location.name)
        {
            return Err(format!(
                "Unknown Receive Location '{}'",
                location.location.name
            ));
        }
    }
    for location in &binding.send_ports {
        node(&location.node)?;
        if !design.send_ports.iter().any(|entry| {
            entry.name == location.location.name
                || entry.leaves_by().contains(&location.location.name)
        }) {
            return Err(format!(
                "Unknown Send Location '{}'",
                location.location.name
            ));
        }
    }
    for work in &binding.work_processes {
        node(&work.node)?;
        if !design
            .work_processes
            .iter()
            .any(|entry| entry.name == work.name)
        {
            return Err(format!("Unknown Work Process '{}'", work.name));
        }
    }
    Ok(())
}

/// Apply an explicitly selected environment profile to a staged design.
/// Existing bindings must agree. No other Integration can be changed.
///
/// # Errors
/// Reject conflicts, foreign bindings and references outside the target.
pub fn import_with_bindings(target: &str, text: &str, profile: &str) -> Result<String, String> {
    let mut candidate = super::import(target, text)?;
    check_settings(&read::<toml::Value>(profile)?)?;
    let profile: Profile = read(profile)?;
    let designs = crate::applications(text)?;
    let nodes = crate::cluster::nodes(target)?.into_iter().collect();
    let site: Site = read(target)?;
    let parties = crate::party::parties(target)?;
    let mut add = Profile {
        applications: Vec::new(),
    };
    let mut seen = Names::new();
    for binding in profile.applications {
        let name = &binding.name;
        if !seen.insert(name.clone()) {
            return Err(format!("Duplicate binding for '{name}'"));
        }
        let design = designs
            .iter()
            .find(|design| &design.name == name)
            .ok_or_else(|| format!("Integration '{name}' is outside this package"))?;
        validate(&binding, design, &nodes)?;
        check_parties(&binding, &parties)?;
        if let Some(old) = site.applications.iter().find(|old| &old.name == name) {
            if old != &binding {
                return Err(super::conflicts::changed("binding", name, old, &binding)?);
            }
        } else {
            add.applications.push(binding);
        }
    }
    if !add.applications.is_empty() {
        candidate.push_str("\n\n");
        candidate.push_str(&write(&add)?);
    }
    super::inventory::read(&candidate)?;
    Ok(candidate)
}

pub(super) fn require_party(
    parties: &[crate::PartyConfiguration],
    name: &str,
    purpose: xcore::Purpose,
) -> Result<(), String> {
    let mut matching = parties.iter().filter(|party| party.name == name);
    if let Some(party) = matching.next()
        && matching.next().is_none()
        && party.identities.iter().any(|id| id.purpose.allows(purpose))
    {
        return Ok(());
    }
    Err(format!(
        "Target needs one Party '{name}' with a {purpose:?} identity"
    ))
}

fn check_parties(
    binding: &ApplicationBinding,
    parties: &[crate::PartyConfiguration],
) -> Result<(), String> {
    for entry in &binding.receive_locations {
        for name in &entry.location.accept.party {
            require_party(parties, name, xcore::Purpose::Receive)?;
        }
    }
    for entry in binding.receive_locations.iter().chain(&binding.send_ports) {
        if let Some(name) = &entry.location.party {
            require_party(parties, name, xcore::Purpose::Send)?;
        }
    }
    Ok(())
}

pub(super) fn check_site(source: &str, names: &Names) -> Result<(), String> {
    let site: Site = read(source)?;
    let parties = crate::party::parties(source)?;
    for binding in site.applications {
        if names.contains(&binding.name) {
            check_parties(&binding, &parties)?;
        }
    }
    Ok(())
}

pub(super) fn validate_shape(text: &str) -> Result<(), String> {
    toml::from_str::<Profile>(text)
        .map(|_| ())
        .map_err(|_| "Binding value does not match the target field type".to_owned())
}
