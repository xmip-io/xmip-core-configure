//! Work the placement refuses, as [`super::placing`] holds it beside what it
//! places: each sentence refusing work no node satisfies, with that work,
//! so a reader of the cluster shows what is placed beside what is not
//! ([`super::running::runs`]), the one way work is said in a refusal and a
//! Report, and the refusal [`super::placements`] answers.

use std::collections::{BTreeMap, BTreeSet};

use super::{Placed, Placement};

/// Work no node satisfies: its list, Application and name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Untaken {
    pub placed: Placed,
    pub application: String,
    pub name: String,
}

impl Untaken {
    /// It in a refusal: `the Send Port 'To A' of 'Orders'`.
    #[must_use]
    pub fn said(&self) -> String {
        said(self.placed, &self.name, &self.application)
    }
}

/// Each sentence refusing work, with the work it refuses.
pub type Refused = Vec<(String, Vec<Untaken>)>;

/// The refusal of each two of `placements` whose names fold alike
/// ([`super::far_ends::folded`]), a line each naming both; `None` where none
/// do. The folded name is a Location's folder, its far end user and its
/// secret, so two of one would share all three. A Work Process has none.
pub(super) fn folded_alike(placements: &[Placement]) -> Option<String> {
    let mut first: BTreeMap<String, &Placement> = BTreeMap::new();
    let mut alike = BTreeSet::new();
    for one in placements
        .iter()
        .filter(|one| one.placed != Placed::Process)
    {
        let held = *first.entry(one.folded()).or_insert(one);
        // One Send Port is placed on each node that may execute it.
        let one_work = held.placed == one.placed
            && held.application == one.application
            && held.name == one.name;
        if !one_work {
            alike.insert(format!(
                "{} and {} both have the folder, the far end user and the secret '{}'; \
                 names differing only in case or in characters that are no letter or digit \
                 fold alike, so one of them requires another name",
                held.said(),
                one.said(),
                one.folded()
            ));
        }
    }
    let alike: Vec<String> = alike.into_iter().collect();
    (!alike.is_empty()).then(|| alike.join("\n"))
}

/// `work` refused by `sentence`, beside the work `refused` holds refused by
/// the same sentence.
pub(super) fn refuse(refused: &mut Refused, sentence: String, work: Untaken) {
    match refused.iter_mut().find(|(held, _)| *held == sentence) {
        Some((_, works)) => works.push(work),
        None => refused.push((sentence, vec![work])),
    }
}

/// Every sentence of `refused`, a line each, naming the work it refuses:
/// `... Not placed: the Send Port 'To A' of 'Orders'.`
pub(super) fn said_all(refused: &Refused) -> String {
    let said: Vec<String> = refused
        .iter()
        .map(|(sentence, works)| {
            let works: Vec<String> = works.iter().map(Untaken::said).collect();
            format!("{sentence} Not placed: {}.", works.join(", "))
        })
        .collect();
    said.join("\n")
}

/// The work `name` of `application`, in `placed`'s list, as a refusal and a
/// Report say it: `the Send Port 'To A' of 'Orders'`.
pub(super) fn said(placed: Placed, name: &str, application: &str) -> String {
    format!("the {} '{name}' of '{application}'", placed.said())
}
