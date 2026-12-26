//! What a portable document may carry, by what is declared safe: a setting
//! its own technology or unit declares and does not declare a secret, and an
//! address with no user information and no parameter its transport leaves
//! undeclared. Whatever no declaration covers is refused, by its name and
//! never by its value.

use std::collections::BTreeMap;

use toml::{Table, Value};
use xcore::settings::{Kind, Settings};

use crate::connection::{check_user, parameters, reserved};
use crate::modules::{ModuleConfiguration, declared as unit_settings, declared_in};
use crate::{Declarations, party};

/// A key path from the document's top, a list's entry by its place in it.
pub(super) type Path = Vec<String>;

/// What the document the design meets declares: its technologies' settings
/// by the caller, its units' by its `[[modules]]`, and the endpoints its
/// Parties name.
pub(super) struct Known<'a> {
    declared: &'a Declarations,
    modules: Vec<ModuleConfiguration>,
    /// Each Party connection's address, by the Party's name and its own.
    endpoints: BTreeMap<(String, String), String>,
}

struct Found {
    at: Path,
    why: String,
}

impl<'a> Known<'a> {
    pub(super) fn of(document: &Table, declared: &'a Declarations) -> Self {
        let modules = declared_in(document)
            .into_iter()
            .map(|(_, module)| module)
            .collect();
        let mut endpoints = BTreeMap::new();
        for party in tables(document.get(party::PARTIES)) {
            for connection in tables(party.get("connections")) {
                if let (Some(owner), Some(name), Some(address)) = (
                    text(party, "name"),
                    text(connection, "name"),
                    text(connection, "address"),
                ) {
                    endpoints.insert((owner.to_owned(), name.to_owned()), address.to_owned());
                }
            }
        }
        Self {
            declared,
            modules,
            endpoints,
        }
    }

    /// Hold every field of a document that travels.
    pub(super) fn portable(&self, document: &Table) -> Result<(), String> {
        refuse(&self.found(document), |_| true)
    }

    /// Hold the fields a site's values were written to, `written`, and leave
    /// the rest of the site's own document as it is.
    pub(super) fn substituted(&self, document: &Table, written: &[Path]) -> Result<(), String> {
        refuse(&self.found(document), |at| {
            written
                .iter()
                .any(|path| path.starts_with(at) || at.starts_with(path))
        })
    }

    fn found(&self, document: &Table) -> Vec<Found> {
        let mut found = Vec::new();
        self.table(document, &mut Vec::new(), &mut found);
        found
    }

    fn table(&self, table: &Table, at: &mut Path, found: &mut Vec<Found>) {
        for (name, value) in table {
            at.push(name.clone());
            match name.as_str() {
                "settings" => self.settings(value, self.called(table), at, found),
                "contract_settings" => {
                    let contract = text(table, "contract");
                    let by = contract.and_then(|name| self.declared.get(name).copied());
                    self.settings(value, by, at, found);
                }
                _ if reserved(name) => found.push(party_instead(at, name)),
                "address" => {
                    if let Some(Err(why)) = value.as_str().map(|text| self.address(text)) {
                        found.push(Found {
                            at: at.clone(),
                            why,
                        });
                    }
                }
                _ => self.value(value, at, found),
            }
            at.pop();
        }
    }

    fn value(&self, value: &Value, at: &mut Path, found: &mut Vec<Found>) {
        match value {
            Value::Table(table) => self.table(table, at, found),
            Value::Array(items) => {
                for (place, item) in items.iter().enumerate() {
                    at.push(place.to_string());
                    self.value(item, at, found);
                    at.pop();
                }
            }
            _ => {}
        }
    }

    /// The declaration that covers `settings` in `table`: the unit's it
    /// calls, or the transport's its address or Party connection names.
    fn called(&self, table: &Table) -> Option<&'static Settings> {
        if let (Some(module), Some(unit)) = (text(table, "module"), text(table, "unit")) {
            let called = self.modules.iter().find(|one| one.name == module)?;
            return unit_settings(module, called.unit(unit)?).ok();
        }
        let address = text(table, "address")
            .filter(|address| !address.is_empty())
            .or_else(|| self.endpoint(table))?;
        self.transport(address)
    }

    fn endpoint(&self, table: &Table) -> Option<&str> {
        let accepted = || table.get("accept")?.get("party")?.get(0)?.as_str();
        let owner = text(table, "party").or_else(accepted)?.to_owned();
        let name = text(table, "connection")?.to_owned();
        self.endpoints.get(&(owner, name)).map(String::as_str)
    }

    fn transport(&self, address: &str) -> Option<&'static Settings> {
        self.declared.get(net::scheme_of(address).as_str()).copied()
    }

    fn settings(
        &self,
        given: &Value,
        by: Option<&'static Settings>,
        at: &mut Path,
        found: &mut Vec<Found>,
    ) {
        let Value::Table(given) = given else {
            found.push(Found {
                at: at.clone(),
                why: "Expected a table of settings".to_owned(),
            });
            return;
        };
        for (name, value) in given {
            at.push(name.clone());
            match by.and_then(|declared| declared.setting(name)) {
                None => found.push(undeclared(at, name, by)),
                Some(setting) if setting.kind == Kind::Secret => {
                    found.push(party_instead(at, name));
                }
                Some(setting) => {
                    if let Err(why) = self.setting(name, setting.kind, value) {
                        found.push(Found {
                            at: at.clone(),
                            why,
                        });
                    }
                    entries(value, at, found);
                }
            }
            at.pop();
        }
    }

    fn setting(&self, name: &str, kind: Kind, value: &Value) -> Result<(), String> {
        let Some(text) = value.as_str() else {
            return Ok(());
        };
        let held = if kind == Kind::Address {
            self.address(text)
        } else if net::Target::parse(text).is_ok() {
            check_user(text)
        } else {
            Ok(())
        };
        held.map_err(|why| format!("The setting '{name}': {why}"))
    }

    fn address(&self, address: &str) -> Result<(), String> {
        check_user(address)?;
        let declared = self.transport(address);
        for name in parameters(address) {
            let Some(name) = name else {
                return Err("Review the address: it carries a parameter with no name".into());
            };
            let safe = declared
                .and_then(|transport| transport.setting(name))
                .is_some_and(|setting| setting.kind != Kind::Secret);
            if !safe {
                return Err(format!(
                    "Review the address: no declaration covers its parameter '{name}' as safe"
                ));
            }
        }
        Ok(())
    }
}

/// A document as the table it is, for [`Known::of`] and the walk.
pub(super) fn table(text: &str) -> Result<Table, String> {
    super::read(text)
}

/// A declared table's entries, whose names are the site's own.
fn entries(value: &Value, at: &mut Path, found: &mut Vec<Found>) {
    let Value::Table(given) = value else {
        return;
    };
    for (name, value) in given {
        at.push(name.clone());
        if reserved(name) {
            found.push(party_instead(at, name));
        } else if let Some(Err(why)) = value
            .as_str()
            .filter(|text| net::Target::parse(text).is_ok())
            .map(check_user)
        {
            found.push(Found {
                at: at.clone(),
                why: format!("The entry '{name}': {why}"),
            });
        }
        entries(value, at, found);
        at.pop();
    }
}

fn refuse(found: &[Found], concerned: impl Fn(&Path) -> bool) -> Result<(), String> {
    let refused: Vec<&str> = found
        .iter()
        .filter(|one| concerned(&one.at))
        .map(|one| one.why.as_str())
        .collect();
    if refused.is_empty() {
        Ok(())
    } else {
        Err(refused.join("\n"))
    }
}

fn party_instead(at: &Path, name: &str) -> Found {
    Found {
        at: at.clone(),
        why: format!("Use a Party reference instead of '{name}'"),
    }
}

fn undeclared(at: &Path, name: &str, by: Option<&Settings>) -> Found {
    let why = match by {
        Some(settings) => format!(
            "The setting '{name}' is none {} declares, so it cannot be known safe",
            settings.technology
        ),
        None => format!(
            "The setting '{name}' has no declaration here: nothing carried declares what it is for"
        ),
    };
    Found {
        at: at.clone(),
        why,
    }
}

fn text<'a>(table: &'a Table, key: &str) -> Option<&'a str> {
    table.get(key).and_then(Value::as_str)
}

fn tables(list: Option<&Value>) -> impl Iterator<Item = &Table> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
}

#[cfg(test)]
mod tests;
