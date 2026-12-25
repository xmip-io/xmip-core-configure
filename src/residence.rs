//! The identity contexts each node's work operates under, as a cluster's
//! file says them (ADR-0022 clause 2; the Security Report, ADR-0022 and
//! ADR-0072, amendments 2026-12-09), for [`xcore::Residency`], the one
//! evaluation of clauses 3 and 4, to evaluate. A node's Xmip Service runs
//! its Host Service in process (`doc/terminology.md`, *Host Service*), so
//! the work of one node is the work of one Host Service.
//!
//! A Receive Location operates under each mechanism it accepts
//! (`accept.mechanism`), the secret it holds a fact of each. A Send Port
//! operates under whose identities its Send Location presents
//! ([`crate::presenting::presents`]): each `send` identity of the Party
//! presenting, its Party, value and secret facts of it; or Xmip's own
//! certificate, mutual TLS under the node's `[operate]` certificate
//! ([`OWN`]). A Work Process presents nothing of its own and holds no
//! context. The mechanisms are the ones the program reading the file links,
//! handed in (ADR-0068): a word none declares names no context. What the
//! file does not say is said unread, with why: work placed, bound only as
//! its node is deployed; a Send Location's own secret, whose mechanism its
//! technology chooses; a Send Location reached through Ports naming
//! different Parties.

use xcore::{IdentityContext, Mechanism, Mechanisms, Purpose, Residency, Resident};

use crate::application::XmipApplication;
use crate::party::PartyConfiguration;
use crate::placed::Placed;
use crate::placed::running::{Running, runs};
use crate::presenting::{Holder, OWN, presents};
use crate::{ConfiguredLocation, cluster, party, section};

/// The mechanism Xmip's own certificate is presented under, by the name it
/// is declared under: a TLS client certificate.
pub const OWN_MECHANISM: &str = "mutual-tls";

/// One node's work by the identity contexts it operates under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Residence {
    pub node: String,
    /// The contexts its file says, each with its work.
    pub residency: Residency,
    /// Each piece of work whose context the file does not say, and why.
    pub unread: Vec<Unread>,
}

/// Work whose identity context the cluster's file does not say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    /// The work: `the Receive Location 'From A' of 'Orders'`.
    pub work: String,
    pub why: Why,
}

/// Why the file does not say a piece of work's identity context.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Why {
    /// It is placed: its binding is written as its node is deployed.
    Placed,
    /// A Receive Location names no mechanism it accepts under.
    Accepting,
    /// It names a mechanism, by this word, that none of the modules the
    /// program reading the file links declares.
    Unlinked(String),
    /// A Send Location presents its own secret, by this name, under the
    /// mechanism its technology chooses as it connects.
    Own(String),
    /// A Send Location presents a Party that presents nothing, completing
    /// a sentence: `which [[parties]] does not declare`.
    Party { party: String, why: &'static str },
    /// Whose identities a Send Location presents cannot be said: the
    /// sentence [`presents`] refuses it in.
    Holder(String),
}

impl Why {
    /// It, completing a sentence about the work: `is placed, ...`.
    #[must_use]
    pub fn said(&self) -> String {
        match self {
            Self::Placed => "is placed, so its binding, the secret it holds and what it accepts \
                             included, is written as its node is deployed and not in the file"
                .to_string(),
            Self::Accepting => "names no mechanism it accepts under (accept.mechanism)".to_string(),
            Self::Unlinked(word) => format!(
                "operates under '{word}', a mechanism none of the modules the program reading \
                 it links declares"
            ),
            Self::Own(secret) => format!(
                "presents its own secret '{secret}', under the mechanism its technology chooses \
                 as it connects"
            ),
            Self::Party { party, why } => format!("presents the Party '{party}', {why}"),
            Self::Holder(why) => format!("presents no one holder: {why}"),
        }
    }
}

/// The identity contexts each node of the cluster's file `cluster` runs,
/// in the file's order of its nodes, a mechanism found among `mechanisms`.
///
/// # Errors
/// Where the file, its nodes, its Applications or its Parties do not read.
pub fn of(cluster: &str, mechanisms: &dyn Mechanisms) -> Result<Vec<Residence>, String> {
    let runs = runs(cluster)?;
    let parties = party::parties(cluster)?;
    let applications = section::applications(cluster)?;
    let reading = Reading {
        mechanisms,
        parties: &parties,
        applications: &applications,
    };
    let mut residences = Vec::new();
    for node in cluster::nodes(cluster)? {
        let mut residents = Vec::new();
        let mut unread = Vec::new();
        for running in runs.on(&node) {
            let work = running.placement.said();
            match reading.contexts(running) {
                Ok(contexts) => residents.extend(contexts.into_iter().map(|context| Resident {
                    context,
                    work: work.clone(),
                })),
                Err(why) => unread.push(Unread { work, why }),
            }
        }
        residences.push(Residence {
            node,
            residency: Residency::of(residents),
            unread,
        });
    }
    Ok(residences)
}

/// What the contexts are read from.
struct Reading<'r> {
    mechanisms: &'r dyn Mechanisms,
    parties: &'r [PartyConfiguration],
    applications: &'r [XmipApplication],
}

impl Reading<'_> {
    /// The contexts `running` operates under; none for a Work Process.
    fn contexts(&self, running: &Running) -> Result<Vec<IdentityContext>, Why> {
        let placed = running.placement.placed;
        if placed == Placed::Process {
            return Ok(Vec::new());
        }
        let Some(location) = &running.bound else {
            return Err(Why::Placed);
        };
        if placed == Placed::Receive {
            if let Some(name) = &location.party {
                let mut contexts = self.party(name, location)?;
                if !location.accept.mechanism.is_empty() {
                    contexts.extend(self.accepting(location)?);
                }
                return Ok(contexts);
            }
            return self.accepting(location);
        }
        let application = self
            .applications
            .iter()
            .find(|one| one.name == running.placement.application);
        let (ports, groups) = application.map_or((&[][..], &[][..]), |one| {
            (&one.send_ports[..], &one.send_port_groups[..])
        });
        let presenting = presents(location, ports, groups).map_err(Why::Holder)?;
        match presenting.holder {
            Holder::Xmip => Ok(vec![
                IdentityContext::new(&self.named(OWN_MECHANISM)?).with("certificate", OWN),
            ]),
            Holder::Party(party) => self.party(&party, location),
            Holder::Own(secret) => Err(Why::Own(secret)),
        }
    }

    /// The contexts a Receive Location accepting what `location` accepts
    /// operates under.
    fn accepting(&self, location: &ConfiguredLocation) -> Result<Vec<IdentityContext>, Why> {
        let words = &location.accept.mechanism;
        if words.is_empty() {
            return Err(Why::Accepting);
        }
        words
            .iter()
            .map(|word| {
                let context = IdentityContext::new(&self.named(word)?);
                Ok(match &location.secret {
                    Some(secret) => context.with("secret", secret.as_str()),
                    None => context,
                })
            })
            .collect()
    }

    /// The contexts the Party `party`'s `send` identities operate under.
    fn party(
        &self,
        party: &str,
        location: &ConfiguredLocation,
    ) -> Result<Vec<IdentityContext>, Why> {
        if let Some(why) = crate::presenting::sending(self.parties, party) {
            return Err(Why::Party {
                party: party.to_string(),
                why,
            });
        }
        let declared = self
            .parties
            .iter()
            .find(|one| one.name == party)
            .ok_or(Why::Placed)?;
        let selected = crate::connection::outgoing(declared, location).map_err(Why::Holder)?;
        let sending = declared
            .configured_for(Purpose::Send)
            .filter(|identity| selected.is_none_or(|one| one == *identity));
        sending
            .map(|identity| {
                let context = IdentityContext::new(&self.named(&identity.mechanism)?)
                    .with("party", party)
                    .with("value", identity.value.as_str());
                Ok(match &identity.secret {
                    Some(secret) => context.with("secret", secret.as_str()),
                    None => context,
                })
            })
            .collect()
    }

    /// The mechanism declared as `word`.
    fn named(&self, word: &str) -> Result<Mechanism, Why> {
        self.mechanisms
            .named(word)
            .ok_or_else(|| Why::Unlinked(word.to_string()))
    }
}

#[cfg(test)]
mod tests;
