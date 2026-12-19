//! The bindings of placed work written as TOML, to stand beside the
//! cluster's file: what `xmip-service --slice --bind` slices, and what the
//! System Tests bind the work they place by.

use std::fmt::Write as _;

use super::{Binding, Placed, Placement};

/// The bindings of `placements`, each bound as `bound` says, as TOML to
/// stand beside the cluster's file: one `[[applications]]` for each
/// Application placed. A Work Process is bound by its name and its node
/// alone, and `bound` is not asked of it.
#[must_use]
#[expect(
    clippy::let_underscore_must_use,
    reason = "writing into a String cannot fail"
)]
pub fn written(placements: &[Placement], bound: impl Fn(&Placement) -> Binding) -> String {
    let mut text = String::new();
    let mut application: Option<&str> = None;
    for placement in placements {
        if application != Some(placement.application.as_str()) {
            application = Some(&placement.application);
            let _ = write!(
                text,
                "\n[[applications]]\nname = {}\n",
                quoted(&placement.application)
            );
        }
        let list = placement.placed.list();
        if placement.placed == Placed::Process {
            let _ = write!(
                text,
                "\n[[applications.{list}]]\nname = {}\nnode = {}\n",
                quoted(&placement.name),
                quoted(&placement.node),
            );
            continue;
        }
        let binding = bound(placement);
        let _ = write!(
            text,
            "\n[[applications.{list}]]\nname = {}\nnode = {}\nstart = true\n\
             address = {}\n",
            quoted(&placement.name),
            quoted(&placement.node),
            quoted(&binding.address),
        );
        if let Some(peer) = &binding.external_peer {
            let parties: Vec<String> = peer.parties.iter().map(|one| quoted(one)).collect();
            let _ = writeln!(
                text,
                "external_peer = {{ name = {}, parties = [{}] }}",
                quoted(&peer.name),
                parties.join(", ")
            );
        }
        if let Some(secret) = &binding.secret {
            let _ = writeln!(text, "secret = {}", quoted(secret));
        }
        if !binding.settings.is_empty() {
            let _ = writeln!(text, "[applications.{list}.settings]");
            for (key, value) in &binding.settings {
                let _ = writeln!(text, "{key} = {}", quoted(value));
            }
        }
        if binding.accepting {
            let _ = writeln!(
                text,
                "[applications.{list}.accept]\nmechanism = [\"circumstance\"]\n\
                 transport = \"claimed\""
            );
        }
    }
    text
}

/// `text` as a TOML string, quoted and escaped as TOML writes it.
#[must_use]
pub fn quoted(text: &str) -> String {
    toml::Value::String(text.to_string()).to_string()
}
