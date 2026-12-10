//! Work the placement refuses, as [`super::placing`] holds it beside what it
//! places: each sentence refusing work no node satisfies, with that work,
//! so a reader of the cluster shows what is placed beside what is not
//! ([`super::running::runs`]), the one way work is said in a refusal and a
//! Report, and the refusal [`super::placements`] answers.

use super::Placed;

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
