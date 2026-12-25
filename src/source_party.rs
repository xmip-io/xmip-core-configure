//! The declared source of a Stream is observation metadata (ADR-0052).
//! Only the independent accept policy controls admission.

use crate::{ConfiguredLocation, DesignedReceiveLocation, PartyConfiguration, XmipApplication};

pub(crate) const MEANING: (&str, &str) = (
    "from_party",
    "The Party shown as the source. A Receive Location overrides its Receive Port. \
     This grants no access. Use accept.party separately to restrict authentication.",
);

impl XmipApplication {
    /// Resolve within this Integration even when another has the same Port name.
    #[must_use]
    pub fn source_party<'a>(&'a self, location: &'a DesignedReceiveLocation) -> Option<&'a str> {
        location.from_party.as_deref().or_else(|| {
            let name = location.receive_port.as_deref()?;
            self.receive_ports
                .iter()
                .find(|port| port.name == name)?
                .from_party
                .as_deref()
        })
    }
}

pub(crate) fn check_locations(
    document: &crate::XmipConfigurationDocument,
    problems: &mut Vec<String>,
) {
    let bound_receives = document.applications.iter().flat_map(|binding| {
        binding
            .receive_locations
            .iter()
            .map(|bound| &bound.location)
    });
    for location in document.receive_locations.iter().chain(bound_receives) {
        problems.extend(crate::party::accepted_problems(&document.parties, location));
    }
    let sends = document
        .applications
        .iter()
        .flat_map(|binding| binding.send_ports.iter().map(|bound| &bound.location));
    for location in document.send_locations.iter().chain(sends) {
        if location.from_party.is_some() {
            problems.push(format!(
                "Send Location '{}' cannot name from_party",
                location.name
            ));
        }
    }
    for location in &document.receive_locations {
        location.check_source(&document.parties, problems);
    }
}

impl ConfiguredLocation {
    pub(crate) fn bind_source(
        &mut self,
        source: Option<&str>,
        parties: &[PartyConfiguration],
        problems: &mut Vec<String>,
    ) {
        if let Some(name) = source {
            if self
                .from_party
                .as_deref()
                .is_some_and(|other| other != name)
            {
                problems.push(format!("conflicting from_party for '{}'", self.name));
            }
            self.from_party = Some(name.to_string());
        }
        self.check_source(parties, problems);
    }

    /// A single accepted Party also identifies the source unambiguously.
    #[must_use]
    pub fn source_party(&self) -> Option<&str> {
        self.from_party
            .as_deref()
            .or(match self.accept.party.as_slice() {
                [one] => Some(one.as_str()),
                _ => None,
            })
    }

    fn check_source(&self, parties: &[PartyConfiguration], problems: &mut Vec<String>) {
        let Some(name) = &self.from_party else { return };
        if !parties.iter().any(|party| party.name == *name) {
            problems.push(format!(
                "Receive Location '{}' names undeclared from_party '{name}'",
                self.name
            ));
        } else if !self.accept.party.is_empty() && !self.accept.party.contains(name) {
            problems.push(format!(
                "Receive Location '{}' excludes from_party '{name}' in accept.party",
                self.name
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::binding::tests::binding;
    use crate::{bind, parse_toml, section};

    #[test]
    fn source_inherits_and_overrides_without_changing_authentication() {
        let text = format!(
            "{}\n[[parties]]\nname='A'\nidentities=[{{mechanism='mutual-tls',\
             purpose='receive',value='CN=A'}}]\n[[parties]]\nname='B'\nidentities=[\
             {{mechanism='mutual-tls',purpose='receive',value='CN=B'}}]\n",
            binding(0).replace(
                "[[xmip_applications.receive_ports]]",
                "[[xmip_applications.receive_ports]]\nfrom_party='A'"
            )
        );
        let mut document = parse_toml(&text).expect("node");
        for party in &mut document.parties {
            party.id = Some(crate::party::mint());
        }
        let mut designs = section::applications(&text).expect("design");
        let location = &mut document.applications[0].receive_locations[0].location;
        location.accept.mechanism = vec!["circumstance".into()];
        let original = location.clone();
        let inherited = bind(&document, &designs).expect("default");
        assert_eq!(inherited.receive_locations[0].source_party(), Some("A"));
        designs[0].receive_locations[0].from_party = Some("B".into());
        let bound = bind(&document, &designs).expect("override");
        let mut actual = bound.receive_locations[0].clone();
        assert_eq!(actual.from_party.take().as_deref(), Some("B"));
        assert_eq!(actual, original);
        document.applications[0].receive_locations[0]
            .location
            .accept
            .party = vec!["A".into()];
        let errors = bind(&document, &designs).expect_err("contradiction");
        assert!(errors.iter().any(|why| why.contains("excludes from_party")));
        designs[0].receive_locations[0].from_party = Some("unknown".into());
        assert!(bind(&document, &designs).is_err());
    }
}
