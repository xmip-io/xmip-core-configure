//! Stage a cluster from explicit TOML references. Keep the source layout and comments.
use super::screen::{self, Known, Path};
use super::variables;
use crate::Declarations;
use toml_edit::{DocumentMut, Item, TableLike, Value};

/// Apply a site values file to a design for review without publishing it.
///
/// # Errors
/// A malformed document, an unresolved reference, or a value written to a
/// field that names a credential, a setting `declared` and the design's
/// modules do not cover, or an address that embeds one.
pub fn preprocess(design: &str, site: &str, declared: &Declarations) -> Result<String, String> {
    let values = variables::site_values(site)?;
    let mut document = design
        .parse::<DocumentMut>()
        .map_err(|_error| "Expected a TOML cluster design".to_owned())?;
    let mut written = Vec::new();
    walk(
        document.as_table_mut(),
        &values,
        &mut Vec::new(),
        &mut written,
    )?;
    let candidate = document.to_string();
    let read = screen::table(&candidate)?;
    Known::of(&read, declared).substituted(&read, &written)?;
    Ok(candidate)
}

fn walk(
    table: &mut dyn TableLike,
    values: &toml::Table,
    path: &mut Path,
    written: &mut Vec<Path>,
) -> Result<(), String> {
    for (key, item) in table.iter_mut() {
        path.push(key.get().to_owned());
        match item {
            Item::Table(child) => walk(child, values, path, written)?,
            Item::ArrayOfTables(children) => {
                for (place, child) in children.iter_mut().enumerate() {
                    path.push(place.to_string());
                    walk(child, values, path, written)?;
                    path.pop();
                }
            }
            Item::Value(value) => replace(value, values, path, written)?,
            Item::None => {}
        }
        path.pop();
    }
    Ok(())
}

fn replace(
    value: &mut Value,
    values: &toml::Table,
    path: &mut Path,
    written: &mut Vec<Path>,
) -> Result<(), String> {
    match value {
        Value::Array(items) => {
            for (place, item) in items.iter_mut().enumerate() {
                path.push(place.to_string());
                replace(item, values, path, written)?;
                path.pop();
            }
        }
        Value::InlineTable(table) if table.contains_key("variable") => {
            let name = table
                .get("variable")
                .and_then(Value::as_str)
                .filter(|name| !name.trim().is_empty() && table.len() == 1)
                .ok_or_else(|| "A binding variable needs a name and no other fields".to_owned())?;
            let supplied = variables::scalar(values, name)?;
            written.push(path.clone());
            let mut next = supplied
                .to_string()
                .parse::<Value>()
                .map_err(|_error| "Cannot represent the site value in TOML".to_owned())?;
            *next.decor_mut() = value.decor().clone();
            *value = next;
        }
        Value::InlineTable(table) => walk(table, values, path, written)?,
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::declared;
    use super::*;

    #[test]
    fn typed_review_keeps_comments_nodes_and_literal_text() {
        let cluster = crate::fixture::test_cluster();
        let node = &cluster.with_role("sending").name;
        let design = r#"# Design
[service]
short_name = { variable = "site" } # selected
[nodes.<node>]
roles = "sending"
[[nodes.<node>.send_locations]]
name = "orders"
address = { variable = "out" }
start = { variable = "enabled" }
settings = { attempts = { variable = "count" }, list = [{ variable = "rate" }] }
"#
        .replace("<node>", node);
        let site = r#"[variables]
site = "Target"
out = 'file:///site/{ variable = "site" }'
enabled = true
count = 4
rate = 1.5
"#;
        let review = preprocess(&design, site, &declared()).expect("review");
        assert!(review.starts_with("# Design"));
        assert!(review.contains("# selected"));
        assert_eq!(crate::cluster::nodes(&review).unwrap(), [node.as_str()]);
        let doc = review.parse::<toml::Table>().unwrap();
        assert_eq!(doc["service"]["short_name"].as_str(), Some("Target"));
        let location = &doc["nodes"][node.as_str()]["send_locations"][0];
        assert_eq!(location["start"].as_bool(), Some(true));
        assert_eq!(location["settings"]["attempts"].as_integer(), Some(4));
        assert_eq!(location["settings"]["list"][0].as_float(), Some(1.5));
        assert_eq!(
            location["address"].as_str(),
            Some(r#"file:///site/{ variable = "site" }"#)
        );
        assert_eq!(preprocess(&review, site, &declared()).unwrap(), review);
    }

    #[test]
    fn no_secret_expansion_or_value_in_errors() {
        let site = "[variables]\nx = 'https://private@server/'\n";
        for field in [
            "password",
            "passphrase",
            "settings.api_key",
            "address",
            "secret",
        ] {
            let source = format!("{field} = {{ variable = 'x' }}");
            let error = preprocess(&source, site, &declared()).unwrap_err();
            assert!(!error.contains("private"));
        }
        let source = "start = { variable = 'x' }";
        for invalid in [
            "[variables]",
            "[variables]\nx = [1]",
            "[service]",
            "x = 'private'",
        ] {
            assert!(preprocess(source, invalid, &declared()).is_err());
        }
        assert!(preprocess("start = {variable='x', other=true}", site, &declared()).is_err());
    }
}
