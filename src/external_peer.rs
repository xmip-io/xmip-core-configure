//! The external machine a Location crosses to or from, as its environment
//! names it, and the Parties that machine serves. Observation metadata only:
//! this never admits an identity or grants access.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalPeer {
    pub name: String,
    #[serde(default)]
    pub parties: Vec<String>,
}

impl ExternalPeer {
    /// Read the Parties of `name` from the cluster's environment. A machine
    /// without an association is shown by its name alone.
    ///
    /// # Errors
    /// The file is not TOML or the association is not a list of names.
    pub fn of(cluster: &str, name: &str) -> Result<Self, String> {
        let file: toml::Table = cluster.parse().map_err(|why| format!("{why}"))?;
        let parties = file
            .get("environment")
            .and_then(|one| one.get("far_ends"))
            .and_then(|one| one.get("parties"))
            .and_then(|one| one.get(name));
        let parties = match parties {
            None => Vec::new(),
            Some(value) => value
                .as_array()
                .ok_or_else(|| format!("external machine '{name}' requires a list of Party names"))?
                .iter()
                .map(|one| {
                    one.as_str()
                        .filter(|one| !one.trim().is_empty())
                        .map(str::to_string)
                        .ok_or_else(|| {
                            format!("external machine '{name}' requires nonempty Party names")
                        })
                })
                .collect::<Result<_, _>>()?,
        };
        Ok(Self {
            name: name.to_string(),
            parties,
        })
    }

    /// The machine's display label, followed by its associated Parties.
    #[must_use]
    pub fn label(&self) -> String {
        format!("{}\n{}", self.name, self.parties.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn machine_and_parties_come_from_the_environment_and_survive_a_binding() {
        let source =
            "[environment.far_ends.parties]\nOtherReceiver = [\"Partner One\", \"Partner Two\"]";
        let peer = ExternalPeer::of(source, "OtherReceiver").expect("association reads");
        assert_eq!(peer.label(), "OtherReceiver\nPartner One, Partner Two");
        let source = concat!(
            "name = \"Out\"\naddress = \"file:///out\"\n",
            "external_peer = { name = \"OtherReceiver\", ",
            "parties = [\"Partner One\", \"Partner Two\"] }"
        );
        let location: crate::ConfiguredLocation = toml::from_str(source).expect("binding reads");
        assert_eq!(location.external_peer, Some(peer));
        assert!(ExternalPeer::of("[environment.far_ends.parties]\na = 3", "a").is_err());
        assert_eq!(
            ExternalPeer::of("", "Unknown")
                .expect("no association")
                .name,
            "Unknown"
        );
    }
}
