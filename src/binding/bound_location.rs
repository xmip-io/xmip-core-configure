//! Resolve a node's bound Locations against their declared designs.
use super::{BoundLocation, ConfiguredLocation};

/// What a node takes of the bound Locations of one kind.
pub(super) struct Taken<'a, T> {
    /// The bound Locations whose `node` is this node.
    pub(super) locations: Vec<ConfiguredLocation>,
    /// Their designs, in the same order.
    pub(super) designs: Vec<&'a T>,
    /// The names bound that the Application does not declare.
    pub(super) undeclared: Vec<String>,
}

pub(super) fn taken<'a, T>(
    locations: &[BoundLocation],
    declared: &'a [T],
    name_of: impl Fn(&T) -> &str,
    node: &str,
) -> Taken<'a, T> {
    let mut taken = Taken {
        locations: Vec::new(),
        designs: Vec::new(),
        undeclared: Vec::new(),
    };
    for location in locations {
        let wanted = location.location.name.as_str();
        match declared.iter().find(|design| name_of(design) == wanted) {
            Some(design) if location.node == node => {
                taken.locations.push(location.location.clone());
                taken.designs.push(design);
            }
            Some(_) => {}
            None => taken.undeclared.push(wanted.to_owned()),
        }
    }
    taken
}
