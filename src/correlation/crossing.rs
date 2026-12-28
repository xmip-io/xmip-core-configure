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

/// One point a path goes through: how a person names it in the path, and
/// the sets it takes there, in order.
struct Point<'a> {
    named: String,
    sets: Vec<&'a str>,
}

/// Every point of `bound` a path starts at, goes through and ends at: its
/// Receive Locations, its Work Processes `work_processes` (each a name and
/// the set it names) after none at all, and its Send Ports, each reached by
/// a Send Port Group naming a set before it is reached alone. Every path is
/// one of each, so a path is told by its three places here.
struct Points<'a> {
    receives: Vec<Point<'a>>,
    middles: Vec<Point<'a>>,
    sends: Vec<Point<'a>>,
}

/// A path by the places of its three points in [`Points`]. The least is the
/// first, and the one a refusal names.
type Path = (usize, usize, usize);

impl<'a> Points<'a> {
    fn of(bound: &'a Bound, work_processes: &'a [(String, String)]) -> Self {
        let mut middles = vec![Point {
            named: String::new(),
            sets: Vec::new(),
        }];
        middles.extend(work_processes.iter().map(|(name, set)| Point {
            named: format!(" through the Work Process '{name}'"),
            sets: vec![set.as_str()],
        }));
        Self {
            receives: receives(bound),
            middles,
            sends: sends(bound),
        }
    }

    fn named(&self, (receive, middle, send): Path) -> String {
        format!(
            "{}{} to {}",
            self.receives[receive].named, self.middles[middle].named, self.sends[send].named
        )
    }

    /// Each set taken before another, and the first path that does. Two sets
    /// are taken at one point or at two, and the first path taking them
    /// there goes through the first points that take them and through the
    /// first of the others: found by pairs of sets, never by every path.
    fn before(&self) -> BTreeMap<(&'a str, &'a str), Path> {
        let mut before = BTreeMap::new();
        if self.receives.is_empty() || self.sends.is_empty() {
            return before;
        }
        let mut take = |earlier: &'a str, later: &'a str, path: Path| {
            if earlier != later {
                before
                    .entry((earlier, later))
                    .and_modify(|held: &mut Path| *held = path.min(*held))
                    .or_insert(path);
            }
        };
        for (at, point) in self.receives.iter().enumerate() {
            for (earlier, later) in ordered(&point.sets) {
                take(earlier, later, (at, 0, 0));
            }
        }
        for (at, point) in self.sends.iter().enumerate() {
            for (earlier, later) in ordered(&point.sets) {
                take(earlier, later, (0, 0, at));
            }
        }
        let [receives, middles, sends] =
            [&self.receives, &self.middles, &self.sends].map(|points| first_taking(points));
        for (&earlier, &receive) in &receives {
            for (&later, &middle) in &middles {
                take(earlier, later, (receive, middle, 0));
            }
            for (&later, &send) in &sends {
                take(earlier, later, (receive, 0, send));
            }
        }
        for (&earlier, &middle) in &middles {
            for (&later, &send) in &sends {
                take(earlier, later, (0, middle, send));
            }
        }
        before
    }
}

fn receives(bound: &Bound) -> Vec<Point<'_>> {
    let mut receives = Vec::new();
    for port in &bound.receive_ports {
        for location in &port.receive_locations {
            let sets = [&location.correlation, &port.correlation]
                .into_iter()
                .flatten()
                .map(String::as_str)
                .collect();
            receives.push(Point {
                named: format!("the Receive Location '{}'", location.name),
                sets,
            });
        }
    }
    receives
}

fn sends(bound: &Bound) -> Vec<Point<'_>> {
    let mut by_location: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (location, set) in &bound.send_location_sets {
        by_location.entry(location).or_default().push(set);
    }
    // The Groups naming a set, by each Send Port they reach.
    let mut by_port: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    for group in &bound.send_port_groups {
        let Some(set) = &group.correlation else {
            continue;
        };
        for port in &group.send_ports {
            by_port.entry(port).or_default().push((&group.name, set));
        }
    }
    let mut sends = Vec::new();
    for port in &bound.designed_send_ports {
        let mut sets: Vec<&str> = port.correlation.iter().map(String::as_str).collect();
        for name in port.leaves_by() {
            sets.extend(by_location.get(name.as_str()).into_iter().flatten());
        }
        // Reached by a Group naming a set, the Group's comes first.
        for (group, set) in by_port.get(port.name.as_str()).into_iter().flatten() {
            sends.push(Point {
                named: format!(
                    "the Send Port '{}' by the Send Port Group '{group}'",
                    port.name
                ),
                sets: std::iter::once(*set).chain(sets.iter().copied()).collect(),
            });
        }
        sends.push(Point {
            named: format!("the Send Port '{}'", port.name),
            sets,
        });
    }
    sends
}

/// Every two of `sets`, the earlier first.
fn ordered<'a>(sets: &[&'a str]) -> impl Iterator<Item = (&'a str, &'a str)> {
    sets.iter().enumerate().flat_map(move |(at, &earlier)| {
        let later = sets.get(at + 1..).unwrap_or_default();
        later.iter().map(move |&later| (earlier, later))
    })
}

/// Each set `points` take, and the place of the first point that takes it.
fn first_taking<'a>(points: &[Point<'a>]) -> BTreeMap<&'a str, usize> {
    let mut first = BTreeMap::new();
    for (at, point) in points.iter().enumerate() {
        for &set in &point.sets {
            first.entry(set).or_insert(at);
        }
    }
    first
}

/// The sets of each cycle, by way of any others: every one of a group is
/// taken before every other of it. `pairs` holds each set taken before
/// another; a set in no cycle is a group of its own.
fn cycles<'a>(pairs: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<Vec<&'a str>> {
    let mut after: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut ahead: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (earlier, later) in pairs {
        after.entry(earlier).or_default().push(later);
        after.entry(later).or_default();
        ahead.entry(later).or_default().push(earlier);
        ahead.entry(earlier).or_default();
    }
    // The sets as a walk forward leaves them, and the walks back from the
    // last left: each walk back is one group (Kosaraju).
    let mut seen = BTreeSet::new();
    let mut left = Vec::new();
    for &set in after.keys() {
        left.extend(walked(set, &after, &mut seen));
    }
    let mut seen = BTreeSet::new();
    left.iter()
        .rev()
        .map(|&set| walked(set, &ahead, &mut seen))
        .collect()
}

/// The sets reached from `from` over `edges` and not `seen`, each where the
/// walk leaves it: after every one it reaches.
fn walked<'a>(
    from: &'a str,
    edges: &BTreeMap<&'a str, Vec<&'a str>>,
    seen: &mut BTreeSet<&'a str>,
) -> Vec<&'a str> {
    let mut left = Vec::new();
    if !seen.insert(from) {
        return left;
    }
    let mut walk = vec![(from, 0_usize)];
    while let Some((set, next)) = walk.last_mut() {
        let set = *set;
        let to = edges.get(set).and_then(|to| to.get(*next)).copied();
        *next += 1;
        match to {
            Some(to) if seen.insert(to) => walk.push((to, 0)),
            Some(_) => {}
            None => {
                left.push(set);
                walk.pop();
            }
        }
    }
    left
}

/// Where sets are taken in crossing order among `bound`'s paths: one
/// sentence naming the sets, a path taking each order, and the fix.
#[must_use]
pub fn crossing(bound: &Bound, work_processes: &[(String, String)]) -> Vec<String> {
    let points = Points::of(bound, work_processes);
    let before = points.before();
    let said = |a: &str, b: &str| {
        before.get(&(a, b)).map_or_else(
            || format!("paths through other sets take '{a}' before '{b}'"),
            |path| format!("{} takes '{a}' before '{b}'", points.named(*path)),
        )
    };
    let mut crossed = BTreeSet::new();
    for mut group in cycles(before.keys().copied()) {
        group.sort_unstable();
        crossed.extend(ordered(&group));
    }
    crossed
        .into_iter()
        .map(|(first, second)| {
            format!(
                "the Correlations '{first}' and '{second}' are taken in crossing order: \
                 {}, and {}, so Messages of equal keys could each wait for the other for \
                 ever; take '{first}' before '{second}' on both paths",
                said(first, second),
                said(second, first)
            )
        })
        .collect()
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

    /// Two thousand million paths, whose pairs of sets are eight and whose
    /// first paths are found by the pairs alone.
    #[test]
    fn a_large_configuration_is_checked_by_its_pairs_of_sets_not_its_paths() {
        let mut bound = Bound::default();
        for at in 0..2000 {
            let (from, to) = (format!("From{at}"), format!("To{at}"));
            let (receive, send) = if at == 1999 { ("D", "A") } else { ("A", "D") };
            path(&mut bound, (&from, receive), (&to, send));
        }
        let processes: Vec<_> = (0..500)
            .map(|at| {
                (
                    format!("Work{at}"),
                    if at < 250 { "B" } else { "C" }.to_string(),
                )
            })
            .collect();
        let points = super::Points::of(&bound, &processes);
        let before = points.before();
        assert!(before.len() <= 12, "pairs of four sets: {}", before.len());
        assert_eq!(before[&("A", "C")], (0, 251, 0), "the first path that does");
        assert_eq!(before[&("D", "A")], (1999, 0, 1999));
        let refused = crossing(&bound, &processes);
        assert_eq!(refused.len(), 6, "every two of four sets: {refused:?}");
        assert!(
            refused[2].contains(
                "the Receive Location 'From0' to the Send Port 'To0' takes 'A' before 'D', and \
                 the Receive Location 'From1999' to the Send Port 'To1999' takes 'D' before 'A'"
            ),
            "{}",
            refused[2]
        );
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
