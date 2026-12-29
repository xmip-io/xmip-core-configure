//! Whom to ask about an endpoint: the optional `contact` of a Receive
//! Location, a Send Port and a Party, a person or a group, by the entry a
//! directory holds it under, a name or an e-mail address:
//!
//! ```toml
//! [[xmip_applications.send_ports]]
//! name = "Billing"
//! contact = "erp-support@party-x.example"
//! ```
//!
//! A Receive Location or Send Port that names none is asked about where its
//! Party is ([`Contact::said`]). It grants nothing and is matched against
//! nobody.

use crate::{DesignedReceiveLocation, DesignedSendPort, PartyConfiguration, XmipApplication};

/// The key it is written under.
pub const CONTACT: &str = "contact";

/// What the key means, as an editor's hover and a designer show it.
pub const MEANING: (&str, &str) = (
    CONTACT,
    "Whom to ask about it, a person or a group: the entry a directory holds, a name or an \
     e-mail address. Shown wherever its health is; a Receive Location or Send Port that \
     names none shows its Party's. It grants nothing.",
);

/// The most characters a contact has: an e-mail address's most (RFC 5321),
/// so what is written into every record of an endpoint is bounded.
const LONGEST: usize = 254;

/// Whom to ask, and the Party it was read from where the endpoint names
/// none itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contact<'a> {
    pub whom: &'a str,
    pub party: Option<&'a str>,
}

impl<'a> Contact<'a> {
    /// The endpoint's `own` contact, else the one the Party named `party`
    /// among `parties` has.
    #[must_use]
    pub fn of(
        own: Option<&'a str>,
        party: Option<&str>,
        parties: &'a [PartyConfiguration],
    ) -> Option<Self> {
        if let Some(whom) = own {
            return Some(Self { whom, party: None });
        }
        let party = parties
            .iter()
            .find(|one| Some(one.name.as_str()) == party)?;
        Some(Self {
            whom: party.contact.as_deref()?,
            party: Some(&party.name),
        })
    }

    /// It in words, as an endpoint's health says it: `contact ERP support`,
    /// and whose it is where it is its Party's.
    #[must_use]
    pub fn said(&self) -> String {
        match self.party {
            Some(party) => format!("contact {} of the Party {party}", self.whom),
            None => format!("contact {}", self.whom),
        }
    }
}

/// What is wrong with the contacts `applications` and `parties` name, one
/// sentence each.
pub(crate) fn problems(
    applications: &[XmipApplication],
    parties: &[PartyConfiguration],
) -> Vec<String> {
    let receives = |one: &DesignedReceiveLocation| (one.name.clone(), one.contact.clone());
    let sends = |one: &DesignedSendPort| (one.name.clone(), one.contact.clone());
    let mut named: Vec<(&str, (String, Option<String>))> = Vec::new();
    for application in applications {
        let locations = application.receive_locations.iter().map(receives);
        named.extend(locations.map(|one| ("Receive Location", one)));
        named.extend(
            application
                .send_ports
                .iter()
                .map(sends)
                .map(|one| ("Send Port", one)),
        );
    }
    let of_parties = parties
        .iter()
        .map(|one| (one.name.clone(), one.contact.clone()));
    named.extend(of_parties.map(|one| ("Party", one)));
    named
        .into_iter()
        .filter_map(|(what, (name, contact))| {
            let why = refused(&contact?)?;
            Some(format!("the {what} '{name}' names a contact {why}"))
        })
        .collect()
}

/// Why `contact` is none, completing a sentence.
fn refused(contact: &str) -> Option<&'static str> {
    if contact.trim().is_empty() {
        Some("that is empty: name a person or a group, or leave the key out")
    } else if contact.trim() != contact || contact.contains(char::is_control) {
        Some("with a space around it or a control character in it")
    } else if contact.chars().count() > LONGEST {
        Some("of more than 254 characters")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn party(contact: Option<&str>) -> PartyConfiguration {
        PartyConfiguration {
            contact: contact.map(str::to_string),
            ..PartyConfiguration::new("Supplier", Vec::new())
        }
    }

    #[test]
    fn an_endpoint_s_own_contact_is_read_before_its_party_s() {
        let parties = [party(Some("supplier@example"))];
        let own = Contact::of(Some("ERP support"), Some("Supplier"), &parties);
        assert_eq!(
            own.map(|one| one.said()).as_deref(),
            Some("contact ERP support")
        );

        let through = Contact::of(None, Some("Supplier"), &parties);
        assert_eq!(
            through.map(|one| one.said()).as_deref(),
            Some("contact supplier@example of the Party Supplier")
        );
        assert_eq!(Contact::of(None, None, &parties), None);
        assert_eq!(Contact::of(None, Some("Supplier"), &[party(None)]), None);
    }

    #[test]
    fn a_contact_that_names_nobody_or_breaks_a_line_is_refused_in_words() {
        let long = "a".repeat(LONGEST + 1);
        for wrong in ["", "  ", " ERP", "ERP\nhealth fine", long.as_str()] {
            let said = problems(&[], &[party(Some(wrong))]);
            assert_eq!(said.len(), 1, "{wrong:?}");
            assert!(
                said[0].starts_with("the Party 'Supplier' names a contact "),
                "{said:?}"
            );
        }
        assert_eq!(
            problems(&[], &[party(Some("ERP support")), party(None)]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_receive_location_and_a_send_port_name_theirs_in_the_design() {
        let designs = crate::applications(
            "[[xmip_applications]]\nname = \"Orders\"\n\
             [[xmip_applications.receive_locations]]\nname = \"In\"\ncontact = \"Warehouse\"\n\
             [[xmip_applications.send_ports]]\nname = \"Out\"\ncontact = \"\"\n",
        )
        .expect("the design reads");
        assert_eq!(
            designs[0].receive_locations[0].contact.as_deref(),
            Some("Warehouse")
        );
        let said = problems(&designs, &[]);
        assert_eq!(said.len(), 1);
        assert!(said[0].starts_with("the Send Port 'Out' names a contact that is empty"));
    }
}
