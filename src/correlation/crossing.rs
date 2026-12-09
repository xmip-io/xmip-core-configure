//! Correlation sets taken in crossing order: refused (the owner,
//! 2026-10-27: *Validation refuses a configuration where two paths could
//! take correlation sets in crossing order. Sets are taken in path order*).
//!
//! A Message takes its places in path order — Receive Location, Receive
//! Port, Work Process, Send Port Group, Send Port, Send Location — and
//! holds its Stream's end to end while it waits for the ones after. Where
//! one path takes set `A` before set `B` and another takes `B` before `A`,
//! Messages of equal keys could each hold what the other waits for. A
//! Subscription's filter may match any Message, so every receive point is
//! taken to reach every destination: each path is a receive point's sets,
//! then a Work Process's, then the set of a Send Port Group that reaches a
//! Send Port, the Port's and its Send Locations'. Every pair of sets one
//! path takes in order is an edge; a cycle among them is refused in words,
//! naming the sets, the paths and the fix.

use std::collections::{BTreeMap, BTreeSet};

use crate::Bound;

/// One path's sets in the order it takes them, and how a person names it.
struct Path<'a> {
    named: String,
    sets: Vec<&'a str>,
}

/// Every path through `bound`, its Work Processes `work_processes` (each
/// a name and the set it names) among them.
fn paths<'a>(bound: &'a Bound, work_processes: &'a [(String, String)]) -> Vec<Path<'a>> {
    let mut receives: Vec<(String, Vec<&str>)> = Vec::new();
    for port in &bound.receive_ports {
        for location in &port.receive_locations {
            let sets = [&location.correlation, &port.correlation]
                .into_iter()
                .flatten()
                .map(String::as_str)
                .collect();
            receives.push((format!("the Receive Location '{}'", location.name), sets));
        }
    }
    let mut sends: Vec<(String, Vec<&str>)> = Vec::new();
    for port in &bound.designed_send_ports {
        let mut sets: Vec<&str> = port.correlation.iter().map(String::as_str).collect();
        for name in port.leaves_by() {
            sets.extend(
                bound
                    .send_location_sets
                    .iter()
                    .filter(|(location, _)| location == name)
                    .map(|(_, set)| set.as_str()),
            );
        }
        // Reached by a Group naming a set, the Group's comes first.
        for group in &bound.send_port_groups {
            let Some(set) = &group.correlation else {
                continue;
            };
            if group.send_ports.contains(&port.name) {
                sends.push((
                    format!(
                        "the Send Port '{}' by the Send Port Group '{}'",
                        port.name, group.name
                    ),
                    std::iter::once(set.as_str())
                        .chain(sets.iter().copied())
                        .collect(),
                ));
            }
        }
        sends.push((format!("the Send Port '{}'", port.name), sets));
    }
    let mut middles: Vec<(String, Option<&str>)> = vec![(String::new(), None)];
    middles.extend(work_processes.iter().map(|(name, set)| {
        (
            format!(" through the Work Process '{name}'"),
            Some(set.as_str()),
        )
    }));
    let mut every = Vec::new();
    for (receive, first) in &receives {
        for (middle, between) in &middles {
            for (send, last) in &sends {
                every.push(Path {
                    named: format!("{receive}{middle} to {send}"),
                    sets: first
                        .iter()
                        .copied()
                        .chain(*between)
                        .chain(last.iter().copied())
                        .collect(),
                });
            }
        }
    }
    every
}

/// Where sets are taken in crossing order among `bound`'s paths: one
/// sentence naming the sets, a path taking each order, and the fix.
#[must_use]
pub fn crossing(bound: &Bound, work_processes: &[(String, String)]) -> Vec<String> {
    let paths = paths(bound, work_processes);
    // Each set taken before another, and the first path that does.
    let mut before: BTreeMap<(&str, &str), &str> = BTreeMap::new();
    for path in &paths {
        for (at, &earlier) in path.sets.iter().enumerate() {
            for &later in &path.sets[at + 1..] {
                if earlier != later {
                    before
                        .entry((earlier, later))
                        .or_insert(path.named.as_str());
                }
            }
        }
    }
    // Taken before by way of other sets too: a longer cycle crosses as well.
    let sets: Vec<&str> = before
        .keys()
        .flat_map(|&(a, b)| [a, b])
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut reach: BTreeSet<(&str, &str)> = before.keys().copied().collect();
    for &via in &sets {
        for &from in &sets {
            for &to in &sets {
                if reach.contains(&(from, via)) && reach.contains(&(via, to)) {
                    reach.insert((from, to));
                }
            }
        }
    }
    let said = |a: &str, b: &str| {
        before.get(&(a, b)).map_or_else(
            || format!("paths through other sets take '{a}' before '{b}'"),
            |path| format!("{path} takes '{a}' before '{b}'"),
        )
    };
    let mut problems = Vec::new();
    for (at, &first) in sets.iter().enumerate() {
        for &second in &sets[at + 1..] {
            if reach.contains(&(first, second)) && reach.contains(&(second, first)) {
                problems.push(format!(
                    "the Correlations '{first}' and '{second}' are taken in crossing order: \
                     {}, and {}, so Messages of equal keys could each wait for the other for \
                     ever; take '{first}' before '{second}' on both paths",
                    said(first, second),
                    said(second, first)
                ));
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::crossing;
    use crate::{Bound, BoundReceivePort, DesignedSendPort};

    /// A Receive Location keyed by `receive` at its Port, and a Send Port
    /// keyed by `send`, each by set name.
    fn path(bound: &mut Bound, (location, receive): (&str, &str), (port, send): (&str, &str)) {
        let receiving: BoundReceivePort = toml::from_str(&format!(
            "application = \"Orders\"\nname = \"In{location}\"\n\
             [[receive_locations]]\nname = \"{location}\"\ncorrelation = \"{receive}\"\n"
        ))
        .expect("a Receive Port");
        bound.receive_ports.push(receiving);
        let sending: DesignedSendPort =
            toml::from_str(&format!("name = \"{port}\"\ncorrelation = \"{send}\"\n"))
                .expect("a Send Port");
        bound.designed_send_ports.push(sending);
    }

    #[test]
    fn two_paths_taking_two_sets_in_crossing_order_are_refused_naming_the_fix() {
        let mut bound = Bound::default();
        path(&mut bound, ("FromA", "PerClient"), ("ToA", "PerOrder"));
        path(&mut bound, ("FromB", "PerOrder"), ("ToB", "PerClient"));
        let refused = crossing(&bound, &[]);
        assert_eq!(refused.len(), 1, "{refused:?}");
        for words in [
            "'PerClient' and 'PerOrder' are taken in crossing order",
            "the Receive Location 'FromA' to the Send Port 'ToA' takes 'PerClient' before",
            "the Receive Location 'FromB' to the Send Port 'ToB' takes 'PerOrder' before",
            "take 'PerClient' before 'PerOrder' on both paths",
        ] {
            assert!(refused[0].contains(words), "{words}: {}", refused[0]);
        }
    }

    #[test]
    fn paths_taking_their_sets_in_one_order_are_sound() {
        let mut bound = Bound::default();
        path(&mut bound, ("FromA", "PerClient"), ("ToA", "PerOrder"));
        path(&mut bound, ("FromB", "PerClient"), ("ToB", "PerOrder"));
        assert_eq!(crossing(&bound, &[]), [] as [String; 0]);
    }

    #[test]
    fn a_send_port_groups_set_is_taken_before_its_member_ports() {
        let mut bound = Bound::default();
        path(&mut bound, ("FromA", "A"), ("ToA", "B"));
        let group: crate::SendPortGroup =
            toml::from_str("name = \"Both\"\nsend_ports = [\"ToA\"]\ncorrelation = \"G\"\n")
                .expect("a Send Port Group");
        bound.send_port_groups.push(group);
        // A, then G by the Group, then B at its member: in one order.
        assert_eq!(crossing(&bound, &[]), [] as [String; 0]);
        path(&mut bound, ("FromB", "B"), ("ToB", "G"));
        let refused = crossing(&bound, &[]);
        assert!(
            refused
                .iter()
                .any(|said| said.contains("by the Send Port Group 'Both' takes 'G' before 'B'")),
            "{refused:?}"
        );
    }

    #[test]
    fn a_longer_cycle_through_a_work_process_crosses_too() {
        let mut bound = Bound::default();
        path(&mut bound, ("FromA", "A"), ("ToA", "B"));
        let processes = [("Approval".to_string(), "C".to_string())];
        // A before C (through the Work Process) and C before A nowhere yet.
        assert_eq!(crossing(&bound, &processes), [] as [String; 0]);
        path(&mut bound, ("FromB", "B"), ("ToB", "A"));
        assert_ne!(crossing(&bound, &processes), [] as [String; 0]);
    }
}
