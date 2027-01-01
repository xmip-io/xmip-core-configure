//! Whether every context property of a Xmip Journey that a Correlation's key
//! reads is one a Subscription declares. Said of the cluster's whole file: a
//! Xmip Journey keeps what it was created with on its way to another node, whose
//! slice may not have the Application whose Subscription declares it.

use std::collections::BTreeSet;

use toml::{Table, Value};

use super::{KeyWord, XmipJourneyValue};
use crate::section::SECTIONS;

/// Each key of `cluster`'s Correlations that reads what none of its
/// Subscriptions declares, a sentence each.
pub(crate) fn undeclared(cluster: &Table) -> Vec<String> {
    let declared: BTreeSet<&str> = tables(cluster.get(SECTIONS))
        .flat_map(|application| tables(application.get("subscriptions")))
        .filter_map(|subscription| subscription.get("journey")?.as_table())
        .flat_map(|journey| journey.keys().map(String::as_str))
        .collect();
    let mut undeclared = Vec::new();
    for set in tables(cluster.get("correlations")) {
        let keys = set.get("keys").and_then(Value::as_array);
        for key in keys.into_iter().flatten().filter_map(Value::as_str) {
            // A key that does not read is refused where the set is read.
            if let Ok(KeyWord::Journey(XmipJourneyValue::Property(name))) = KeyWord::read(key)
                && !declared.contains(name.as_str())
            {
                let set = set.get("name").and_then(Value::as_str).unwrap_or_default();
                undeclared.push(format!(
                    "the Correlation '{set}' keys by {key}, and no Subscription declares \
                     it: journey = {{ {name} = … }}"
                ));
            }
        }
    }
    undeclared
}

fn tables(list: Option<&Value>) -> impl Iterator<Item = &Table> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_reading_what_no_subscription_declares_is_refused_and_one_declared_is_not() {
        let file = |declared: &str| -> Table {
            toml::from_str(&format!(
                "[[correlations]]\nname = \"PerRegion\"\nkeys = [\"journey.Region\", \
                 \"journey.depth\"]\n[[xmip_applications]]\nname = \"Orders\"\n\
                 [[xmip_applications.subscriptions]]\nid = \"billing\"\n{declared}"
            ))
            .expect("reads")
        };
        assert_eq!(
            undeclared(&file("journey = { Region = \"EU\" }")),
            <[String; 0]>::default()
        );
        let refused = undeclared(&file("journey = { Regoin = \"EU\" }"));
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(refused[0].contains("'PerRegion' keys by journey.Region"));
    }
}
