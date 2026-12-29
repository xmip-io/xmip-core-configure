//! Which encoding text is in on the wire, as a Location, a Send Port and a
//! Send Port Group name it (ADR-0038, amendment 2026-12-29).
//!
//! A Receive Location's `encoding` says what its text arrives in. What a
//! Message leaves in is the first of three that names one: its Send
//! Location, its Send Port, its Send Port Group ([`leaves_in`]). Where none
//! does, it is the encoding the Message arrived in, which the runtime knows.
//!
//! Two Send Ports leaving by one Send Location may name different encodings,
//! since each Message is written for the Port it leaves through. The Groups
//! one Send Port is in agree, or the node is refused in words: a Message
//! does not say which of them brought it to the Port.

use codec::encoding::Encoding;

use crate::binding::Bound;
use crate::{ConfiguredLocation, DesignedSendPort, SendPortGroup};

/// The key a Location, a Send Port and a Send Port Group name it under.
pub const ENCODING: &str = "encoding";

/// What a Location's `encoding` means, on either side.
pub const LOCATION_ENCODING: &str = "The encoding text is in on the wire, by name: ISO-8859-1, \
     windows-1252, UTF-16, UTF-8. A Receive Location that gives none reads it from the byte \
     order mark, the XML declaration, or the charset its transport was told. A Send Location \
     that gives none takes its Send Port's, then its Send Port Group's; where none of them \
     gives one, a Message leaves in the encoding it arrived in, and in UTF-8 where nothing \
     said one.";

/// What a Send Port's or a Send Port Group's `encoding` means.
pub const PORT_ENCODING: &str = "The encoding text leaves in, by name: ISO-8859-1, windows-1252, \
     UTF-16, UTF-8. The closest to the far end decides: the Send Location's, then its Send \
     Port's, then its Send Port Group's. Where none of them gives one, a Message leaves in the \
     encoding it arrived in, and in UTF-8 where nothing said one. The Send Port Groups one Send \
     Port is in give the same encoding, or none does.";

/// The encoding `said` names, where `at` names one.
fn named(said: Option<&str>, at: &str) -> Result<Option<Encoding>, String> {
    said.map(Encoding::named)
        .transpose()
        .map_err(|why| format!("{at}: its encoding {why}"))
}

impl ConfiguredLocation {
    /// The encoding its `encoding` names, where it names one.
    ///
    /// # Errors
    ///
    /// In words naming the Location, where the name is no encoding's.
    pub fn text_encoding(&self) -> Result<Option<Encoding>, String> {
        named(
            self.encoding.as_deref(),
            &format!("the Location '{}'", self.name),
        )
    }
}

/// The encoding a Message leaving through the Send Port `port` by the Send
/// Location `location` is written in, among the Send Ports `ports` and the
/// Send Port Groups `groups`; none where none of the three names one.
///
/// # Errors
/// In words: a name that is no encoding's, or the Port's Groups not naming
/// one encoding.
pub fn leaves_in(
    location: &ConfiguredLocation,
    port: &str,
    declared: (&[DesignedSendPort], &[SendPortGroup]),
) -> Result<Option<Encoding>, String> {
    match location.text_encoding()? {
        Some(own) => Ok(Some(own)),
        None => above(port, declared),
    }
}

/// The encoding a Message leaving through the Send Port `port` is written in
/// where its Send Location names none: the Port's own, else its Groups'.
///
/// # Errors
/// As [`leaves_in`].
pub fn above(
    port: &str,
    (ports, groups): (&[DesignedSendPort], &[SendPortGroup]),
) -> Result<Option<Encoding>, String> {
    match at_port(port, ports)? {
        Some(own) => Ok(Some(own)),
        // A Port that names its own asks its Groups nothing.
        None => at_groups(port, groups),
    }
}

/// What the Send Port `port` names itself.
fn at_port(port: &str, ports: &[DesignedSendPort]) -> Result<Option<Encoding>, String> {
    let designed = ports.iter().find(|designed| designed.name == port);
    let said = designed.and_then(|designed| designed.encoding.as_deref());
    named(said, &format!("the Send Port '{port}'"))
}

/// What every Send Port Group the Send Port `port` is in names.
fn at_groups(port: &str, groups: &[SendPortGroup]) -> Result<Option<Encoding>, String> {
    let mut agreed: Option<(&str, Option<Encoding>)> = None;
    for group in groups {
        if !group.send_ports.iter().any(|name| name == port) {
            continue;
        }
        let at = format!("the Send Port Group '{}'", group.name);
        let said = named(group.encoding.as_deref(), &at)?;
        match agreed {
            Some((first, other)) if other != said => {
                return Err(format!(
                    "the Send Port '{port}' is in the Send Port Groups '{first}' and '{}', which \
                     do not give one encoding: give it on the Send Port",
                    group.name
                ));
            }
            _ => agreed = Some((&group.name, said)),
        }
    }
    Ok(agreed.and_then(|(_, encoding)| encoding))
}

/// What is wrong with what the Send Ports and Send Port Groups `bound`
/// holds name, one sentence each. A Location's own is said with the rest of
/// its settings (`crate::settings::location_problems`).
#[must_use]
pub fn problems(bound: &Bound) -> Vec<String> {
    let mut problems = Vec::new();
    for group in &bound.send_port_groups {
        let at = format!("the Send Port Group '{}'", group.name);
        problems.extend(named(group.encoding.as_deref(), &at).err());
    }
    for port in &bound.designed_send_ports {
        let declared = (&*bound.designed_send_ports, &*bound.send_port_groups);
        let refused = above(&port.name, declared).err();
        problems.extend(refused.filter(|why| !problems.contains(why)));
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn application(port: &str, groups: &str) -> crate::XmipApplication {
        toml::from_str(&format!(
            "name = \"A\"\n[[send_ports]]\nname = \"Out\"\n{port}\n{groups}"
        ))
        .expect("a design")
    }

    fn group(name: &str, encoding: &str) -> String {
        format!("[[send_port_groups]]\nname = \"{name}\"\nsend_ports = [\"Out\"]\n{encoding}\n")
    }

    fn far(location: &str) -> ConfiguredLocation {
        toml::from_str(&format!(
            "name = \"Far\"\nstart = true\naddress = \"tcp://far.example:1\"\n{location}"
        ))
        .expect("a Location")
    }

    fn left(location: &str, port: &str, groups: &str) -> Result<Option<&'static str>, String> {
        let design = application(port, groups);
        leaves_in(
            &far(location),
            "Out",
            (&design.send_ports, &design.send_port_groups),
        )
        .map(|found| found.map(Encoding::name))
    }

    #[test]
    fn the_closest_to_the_far_end_decides() {
        let latin = "encoding = \"latin1\"";
        let utf16 = "encoding = \"utf-16le\"";
        let utf8 = "encoding = \"utf-8\"";
        let everyone = group("Everyone", utf8);
        assert_eq!(left(latin, utf16, &everyone), Ok(Some("ISO-8859-1")));
        assert_eq!(left("", utf16, &everyone), Ok(Some("UTF-16LE")));
        assert_eq!(left("", "", &everyone), Ok(Some("UTF-8")));
        assert_eq!(left("", "", &group("Everyone", "")), Ok(None));
        assert_eq!(left("", "", ""), Ok(None));
    }

    #[test]
    fn the_groups_of_a_port_give_one_encoding_or_the_port_does() {
        let latin = group("One", "encoding = \"latin1\"");
        let same = group("Two", "encoding = \"ISO-8859-1\"");
        assert_eq!(
            left("", "", &(latin.clone() + &same)),
            Ok(Some("ISO-8859-1"))
        );
        let differing = latin + &group("Two", "");
        let refused = left("", "", &differing).expect_err("they do not agree");
        assert!(
            refused.contains("'One' and 'Two'") && refused.contains("on the Send Port"),
            "{refused}"
        );
        let bound = |port: &str, groups: &str| {
            let design = application(port, groups);
            Bound {
                designed_send_ports: design.send_ports,
                send_port_groups: design.send_port_groups,
                ..Bound::default()
            }
        };
        assert_eq!(problems(&bound("", &differing)), [refused]);
        assert_eq!(
            problems(&bound("encoding = \"utf-8\"", &differing)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_name_that_is_no_encodings_is_refused_where_it_stands() {
        let unknown = "encoding = \"klingon\"";
        let refused = left("", unknown, "").expect_err("no encoding");
        assert!(refused.contains("the Send Port 'Out'"), "{refused}");
        let refused = left("", "", &group("Everyone", unknown)).expect_err("no encoding");
        assert!(
            refused.contains("the Send Port Group 'Everyone'"),
            "{refused}"
        );
    }
}
