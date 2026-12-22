//! Conflict reports identify fields without printing addresses or settings.
use super::{Names, Serialize, read, write};

pub(super) fn changed(
    kind: &str,
    name: &str,
    target: &impl Serialize,
    incoming: &impl Serialize,
) -> Result<String, String> {
    let old: toml::Table = read(&write(target)?)?;
    let new: toml::Table = read(&write(incoming)?)?;
    let fields: Names = old
        .keys()
        .chain(new.keys())
        .filter(|key| old.get(*key) != new.get(*key))
        .cloned()
        .collect();
    let changes: Vec<_> = fields
        .iter()
        .map(|key| {
            let change = match (old.get(key), new.get(key)) {
                (None, _) => "added",
                (_, None) => "removed",
                _ => "changed",
            };
            format!("{key} {change}")
        })
        .collect();
    Ok(format!(
        "Conflicting {kind} '{name}': {}",
        changes.join(", ")
    ))
}
