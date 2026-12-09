//! The firewall an environment declares between a cluster and its far ends
//! (ADR-0028, amendment 2026-12-08): read here once, for every reader.
//!
//! It stands in for the network's own, so it is not Xmip's configuration
//! (the owner, 2026-12-08: *Keep it in a TOML file*). The cluster's file
//! names it in `[environment]`, which no node is given ([`named`]), and it
//! is a file of its own beside it: each opening names the Node capability
//! it is, its direction as the node meets it, the far end and the node it
//! lets through, the protocol, and the path or port. Placement reads the
//! capabilities, never this file (`crate::placed`); the two agree
//! ([`Firewall::agrees`]). The System Tests enforce it as local processes,
//! where nothing else stands between a far end and a node; on machines
//! Deploy-XmipEnvironment writes it as the machines' own firewall rules;
//! and the Firewall Report shows every crossing a node makes, open or closed
//! as declared here ([`Firewall::tried`]).

mod crossing;
#[cfg(test)]
mod tests;

pub use crossing::{ANY_FAR_END, Crossing, Declared, NOT_DECLARED, crossings, every_crossing};

use std::fmt;
use std::path::Path;

use serde::Deserialize;

use crate::cluster::{self, ENVIRONMENT};
use crate::placed::{self, Placed};
use crate::section;

/// The key of `[environment]` naming the firewall's file, a path relative to
/// the cluster's file.
pub const FIREWALL: &str = "firewall";

/// Which way an opening lets a crossing through, as its node meets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// From a far end into the node.
    Inbound,
    /// From the node out to a far end.
    Outbound,
}

impl Direction {
    /// Its word, as the file and every answer write it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Inbound => "inbound",
            Self::Outbound => "outbound",
        }
    }

    /// The direction `word` names.
    fn of(word: &str) -> Option<Self> {
        [Self::Inbound, Self::Outbound]
            .into_iter()
            .find(|direction| direction.word() == word)
    }

    /// What a Location crossing it is placed as.
    const fn placed(self) -> Placed {
        match self {
            Self::Inbound => Placed::Receive,
            Self::Outbound => Placed::Send,
        }
    }
}

/// Where a crossing reaches: a path a file-based Location touches, its name
/// folded (`Placement::folded`), or a TCP or UDP port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Path(String),
    Port(u16),
}

impl fmt::Display for Place {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Path(path) => formatter.write_str(path),
            Self::Port(port) => write!(formatter, "{port}"),
        }
    }
}

/// One opening the firewall declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opening {
    /// The Node capability it is, which its node declares.
    pub capability: String,
    pub direction: Direction,
    pub from: String,
    pub to: String,
    pub protocol: String,
    pub place: Place,
}

impl Opening {
    /// The node of the cluster it opens: `to` inbound, `from` outbound.
    #[must_use]
    pub fn node(&self) -> &str {
        match self.direction {
            Direction::Inbound => &self.to,
            Direction::Outbound => &self.from,
        }
    }

    /// The far end it lets through: the other of the two.
    #[must_use]
    pub fn far_end(&self) -> &str {
        match self.direction {
            Direction::Inbound => &self.from,
            Direction::Outbound => &self.to,
        }
    }

    /// The opening in words.
    #[must_use]
    pub fn said(&self) -> String {
        format!(
            "{} reaches {} over {} at {} ({})",
            self.from, self.to, self.protocol, self.place, self.capability
        )
    }
}

/// One opening as the file writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    capability: String,
    direction: String,
    from: String,
    to: String,
    protocol: String,
    path: Option<String>,
    port: Option<u16>,
}

/// The file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    openings: Vec<Written>,
}

/// The firewall's openings: nothing crosses between a far end and a node
/// that no opening lets through.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Firewall {
    openings: Vec<Opening>,
}

impl Firewall {
    /// The firewall the file `text` declares.
    ///
    /// # Errors
    /// REFUSED, naming the opening, where the text is not TOML of
    /// `[[openings]]`, a direction is neither word, an opening names both a
    /// path and a port or neither, a word is empty, or two openings let the
    /// same crossing through.
    pub fn read(text: &str) -> Result<Self, String> {
        let file: File = toml::from_str(text)
            .map_err(|failure| format!("REFUSED: the firewall's file: {failure}"))?;
        let mut openings: Vec<Opening> = Vec::new();
        for (at, written) in file.openings.into_iter().enumerate() {
            let which = format!("the firewall's opening {}", at + 1);
            let direction = Direction::of(&written.direction).ok_or_else(|| {
                format!(
                    "REFUSED: {which} is '{}', neither inbound nor outbound",
                    written.direction
                )
            })?;
            let place = match (written.path, written.port) {
                (Some(path), None) if !path.trim().is_empty() => Place::Path(path),
                (None, Some(port)) => Place::Port(port),
                _ => return Err(format!("REFUSED: {which} names a path or a port, one")),
            };
            let words = [
                &written.capability,
                &written.from,
                &written.to,
                &written.protocol,
            ];
            if words.iter().any(|word| word.trim().is_empty()) {
                return Err(format!(
                    "REFUSED: {which} names its capability, from, to and protocol"
                ));
            }
            let opening = Opening {
                capability: written.capability,
                direction,
                from: written.from,
                to: written.to,
                protocol: written.protocol,
                place,
            };
            if openings.iter().any(|held| {
                (&held.from, &held.to, &held.place) == (&opening.from, &opening.to, &opening.place)
            }) {
                return Err(format!("REFUSED: {which} repeats: {}", opening.said()));
            }
            openings.push(opening);
        }
        Ok(Self { openings })
    }

    /// Every opening, in the file's order.
    #[must_use]
    pub fn openings(&self) -> &[Opening] {
        &self.openings
    }

    /// The opening that lets `from` reach `to` at `place`.
    ///
    /// # Errors
    /// Where none does: the one sentence a refusal is said and audited in.
    pub fn let_through(&self, from: &str, to: &str, place: &Place) -> Result<&Opening, String> {
        self.openings
            .iter()
            .find(|one| one.from == from && one.to == to && one.place == *place)
            .ok_or_else(|| {
                format!("REFUSED by the firewall: no opening lets {from} reach {to} at {place}")
            })
    }

    /// The far end the opening at `node` for `place` names, `direction` as
    /// the node meets it: what a Location placed there is reached by.
    #[must_use]
    pub fn far_end_at(&self, node: &str, direction: Direction, place: &Place) -> Option<&str> {
        self.openings
            .iter()
            .find(|one| one.direction == direction && one.node() == node && one.place == *place)
            .map(Opening::far_end)
    }

    /// Every far end its openings name in `direction`, each once, in the
    /// file's order: the senders inbound, the receivers outbound.
    #[must_use]
    pub fn far_ends(&self, direction: Direction) -> Vec<&str> {
        let mut named: Vec<&str> = Vec::new();
        for one in self
            .openings
            .iter()
            .filter(|one| one.direction == direction)
        {
            if !named.contains(&one.far_end()) {
                named.push(one.far_end());
            }
        }
        named
    }

    /// Whether the cluster's file `cluster` and the firewall agree: every
    /// opening's node is a node of the file declaring the opening's
    /// capability, at a Location placed there that requires it; every node
    /// declaring a capability an opening names has an opening of it; and
    /// every Location placed requiring one crosses an opening at its node.
    ///
    /// # Errors
    /// Every disagreement, one sentence each, the first opening REFUSED.
    pub fn agrees(&self, cluster: &str) -> Result<(), String> {
        let declared = cluster::capabilities(cluster)?;
        let placements = placed::placements(cluster, &declared)?;
        let requires = requirements(cluster)?;
        let required = |placement: &placed::Placement| -> &[String] {
            requires
                .iter()
                .find(|(kind, name, _)| *kind == placement.placed && *name == placement.name)
                .map_or(&[], |(_, _, words)| words.as_slice())
        };
        let named: Vec<&str> = self
            .openings
            .iter()
            .map(|one| one.capability.as_str())
            .collect();
        let mut said = Vec::new();
        for one in &self.openings {
            let Some((_, capability)) = declared.iter().find(|(node, _)| node == one.node()) else {
                said.push(format!(
                    "{} names {}, no node of the cluster",
                    one.said(),
                    one.node()
                ));
                continue;
            };
            if declared.iter().any(|(node, _)| node == one.far_end()) {
                said.push(format!(
                    "{} names the node {} as its far end",
                    one.said(),
                    one.far_end()
                ));
            }
            if !capability.declared().contains(&one.capability) {
                said.push(format!(
                    "{} does not declare {}",
                    one.node(),
                    one.capability
                ));
            }
            let at = placements.iter().find(|placement| {
                placement.node == one.node()
                    && placement.placed == one.direction.placed()
                    && Place::Path(placement.folded()) == one.place
            });
            match at {
                None => said.push(format!("{}, where nothing is placed", one.said())),
                Some(at) if !required(at).contains(&one.capability) => said.push(format!(
                    "{} is placed on {} without requiring {}",
                    at.name, at.node, one.capability
                )),
                Some(_) => {}
            }
        }
        for (node, capability) in &declared {
            for word in capability
                .declared()
                .iter()
                .filter(|word| named.contains(&word.as_str()))
            {
                if !self
                    .openings
                    .iter()
                    .any(|one| one.node() == node && one.capability == *word)
                {
                    said.push(format!(
                        "{node} declares {word}, and no opening of it is at {node}"
                    ));
                }
            }
        }
        for placement in &placements {
            let Some(word) = required(placement)
                .iter()
                .find(|word| named.contains(&word.as_str()))
            else {
                continue;
            };
            let crossed = self.openings.iter().any(|one| {
                one.node() == placement.node
                    && one.direction.placed() == placement.placed
                    && one.place == Place::Path(placement.folded())
            });
            if !crossed {
                said.push(format!(
                    "{} on {} requires {word}, and no opening lets it through",
                    placement.name, placement.node
                ));
            }
        }
        if said.is_empty() {
            return Ok(());
        }
        Err(format!(
            "REFUSED: the cluster's file and its firewall disagree: {}",
            said.join("; ")
        ))
    }
}

/// Each Receive Location's and Send Port's `requires`, by its kind and name.
fn requirements(cluster: &str) -> Result<Vec<(Placed, String, Vec<String>)>, String> {
    let mut held = Vec::new();
    for application in section::applications(cluster)? {
        for one in &application.receive_locations {
            held.push((Placed::Receive, one.name.clone(), one.requires.clone()));
        }
        for one in &application.send_ports {
            held.push((Placed::Send, one.name.clone(), one.requires.clone()));
        }
    }
    Ok(held)
}

/// The firewall's file the cluster's file `cluster` names in
/// `[environment]`, relative to it; none where it names none.
///
/// # Errors
/// Where the text is not TOML, or names it as anything but a path.
pub fn named(cluster: &str) -> Result<Option<String>, String> {
    let table: toml::Table = cluster
        .parse()
        .map_err(|failure| format!("the cluster's file is not TOML: {failure}"))?;
    match table
        .get(ENVIRONMENT)
        .and_then(|environment| environment.get(FIREWALL))
    {
        None => Ok(None),
        Some(toml::Value::String(path)) if !path.trim().is_empty() => Ok(Some(path.clone())),
        Some(_) => Err(format!(
            "[{ENVIRONMENT}] {FIREWALL} names the firewall's file, a path relative to the \
             cluster's file"
        )),
    }
}

/// The firewall the cluster's file `cluster`, read from `path`, names
/// ([`named`]), read from beside it; none where it names none. Agreement
/// with the file is [`Firewall::agrees`], asked apart.
///
/// # Errors
/// Where the firewall's file cannot be read or does not read.
pub fn beside(cluster: &str, path: &Path) -> Result<Option<Firewall>, String> {
    let Some(name) = named(cluster)? else {
        return Ok(None);
    };
    let file = path.parent().unwrap_or_else(|| Path::new("")).join(name);
    let text = std::fs::read_to_string(&file).map_err(|failure| {
        format!(
            "the firewall {} could not be read: {failure}",
            file.display()
        )
    })?;
    Firewall::read(&text).map(Some)
}
