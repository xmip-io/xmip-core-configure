//! Where each Location placed is bound when the Parties' far ends are
//! machines of their own: the owner's node plan of 2026-11-22, *the external
//! TX's can shoot at any internal RX, so can the internal TX shoot at any
//! external RX*. A Receive Location listens on its own node, over HTTP, so
//! any sending far end pushes to it; or, where its environment says none
//! listens, it fetches from the far end of its turn. A Send Port puts on the
//! far end of its turn. The turn is one rule, [`far_end_of`], which the
//! System Tests and the Systems Tests drive their far ends by, as local
//! processes and on virtual machines alike. Behind a firewall the turn
//! gives way to the opening (the owner, 2026-12-08: *The External `TXn`'s
//! should send in to the Internal `RXn`'s. Should be the same on the TX side
//! of Xmip*): a Location goes to the far end its [`Gate`] opens it to, its
//! node's opening of its path, and to the far end of its turn only where
//! none does.

use super::{Binding, Gate, Placed, Placement, far_end};

/// The port the first Receive Location listens on where the far ends push to
/// it; each next one placed listens on the next.
pub const LISTENING_PORT: u16 = 7480;

/// A Location's name as a folder's, a far end user's, and the path its
/// firewall opening names: lower case, every character but a letter or a
/// digit a dash.
#[must_use]
pub fn folded(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

/// Which of `count` far ends the `at`-th placement of its kind goes to:
/// round robin in the order they are placed, so each far end is reached by
/// every node that sends where there are enough Send Ports.
#[must_use]
pub const fn far_end_of(at: usize, count: usize) -> usize {
    match at.checked_rem(count) {
        Some(turn) => turn,
        None => 0,
    }
}

/// Each Receive Location and Send Port of `placements`, bound over
/// `far_ends`: a Receive Location listening over HTTP on its node, on the
/// next port from [`LISTENING_PORT`], where `listening`, else fetching
/// from the far end of its turn; a Send Port putting on the far end of its
/// turn, a user of its own there ([`far_end`]); behind `gate`, the far end
/// it opens the Location to. A Work Process is bound by nothing and is left
/// out.
#[must_use]
pub fn bound(
    placements: &[Placement],
    far_ends: &[String],
    listening: bool,
    gate: Option<&dyn Gate>,
) -> Vec<(Placement, Binding)> {
    let (mut receive, mut send) = (0_usize, 0_usize);
    let mut destinations = std::collections::BTreeMap::new();
    let mut bound = Vec::new();
    for placement in placements {
        let binding = match placement.placed {
            Placed::Receive if listening => {
                let port = u16::try_from(receive)
                    .ok()
                    .and_then(|at| LISTENING_PORT.checked_add(at))
                    .unwrap_or(LISTENING_PORT);
                receive += 1;
                Binding {
                    address: format!("http://0.0.0.0:{port}/{}", placement.folded()),
                    external_peer: gate.and_then(|gate| gate.opens(placement)).map(|name| {
                        crate::ExternalPeer {
                            name: name.to_string(),
                            parties: Vec::new(),
                        }
                    }),
                    settings: Vec::new(),
                    secret: None,
                    accepting: true,
                }
            }
            Placed::Receive | Placed::Send => {
                let turn = if placement.placed == Placed::Receive {
                    receive += 1;
                    receive - 1
                } else {
                    *destinations
                        .entry((&placement.application, &placement.name))
                        .or_insert_with(|| {
                            send += 1;
                            send - 1
                        })
                };
                let opened = gate.and_then(|gate| gate.opens(placement));
                let host = opened.unwrap_or_else(|| {
                    far_ends
                        .get(far_end_of(turn, far_ends.len()))
                        .map_or("", String::as_str)
                });
                far_end(host)(placement)
            }
            Placed::Process => continue,
        };
        bound.push((placement.clone(), binding));
    }
    bound
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;

    fn placement(placed: Placed, name: &str, node: &str) -> Placement {
        Placement {
            placed,
            application: "A".to_string(),
            name: name.to_string(),
            node: node.to_string(),
            port: None,
        }
    }

    #[test]
    fn the_turn_goes_round_the_far_ends_in_the_order_placed() {
        let given: Vec<usize> = (0..7).map(|at| far_end_of(at, 3)).collect();
        assert_eq!(given, [0, 1, 2, 0, 1, 2, 0]);
        assert_eq!(far_end_of(4, 0), 0, "none is no turn");
    }

    /// Listening, each Receive Location listens on its node on a port of
    /// its own; each Send Port puts on the receiving far end of its turn.
    #[test]
    fn a_receive_location_listens_on_its_own_port_and_a_send_port_puts_on_its_turns() {
        let cluster = crate::fixture::test_cluster();
        let node = |place: usize| cluster.node(place).name.as_str();
        let placements = [
            placement(Placed::Receive, "Orders in", node(0)),
            placement(Placed::Send, "Orders out", node(1)),
            placement(Placed::Receive, "Invoices in", node(2)),
            placement(Placed::Send, "Invoices out", node(3)),
            placement(Placed::Process, "Approval", node(4)),
        ];
        let far_ends = ["receiver-a".to_string(), "receiver-b".to_string()];
        let bound = bound(&placements, &far_ends, true, None);
        let addresses: Vec<&str> = bound.iter().map(|(_, one)| one.address.as_str()).collect();
        assert_eq!(
            addresses,
            [
                "http://0.0.0.0:7480/orders-in",
                "sftp://orders-out@receiver-a:7422",
                "http://0.0.0.0:7481/invoices-in",
                "sftp://invoices-out@receiver-b:7422",
            ]
        );
        assert!(bound[0].1.accepting);
        assert_matches!(bound[0].1.secret, None);
        assert!(!bound[1].1.accepting);
        assert_matches!(bound[1].1.secret, Some(_));
        // Not listening, a Receive Location fetches from the far end of its
        // turn as a Send Port puts on its own: one far end serves them all.
        let fetching = super::bound(&placements, &far_ends[..1], false, None);
        assert_eq!(fetching[0].1.address, "sftp://orders-in@receiver-a:7422");
        assert!(fetching[0].1.accepting);
    }

    /// A gate opening each Location named here to a far end of its own, as
    /// a firewall's openings do (`xmip-core-firewall`).
    struct Opened(Vec<(&'static str, &'static str)>);

    impl Gate for Opened {
        fn opens(&self, placement: &Placement) -> Option<&str> {
            self.0
                .iter()
                .find(|(name, _)| *name == placement.name)
                .map(|(_, far_end)| *far_end)
        }
    }

    /// Behind a gate each Location goes to the far end it opens it to,
    /// whatever its turn; one it opens to none keeps its turn.
    #[test]
    fn behind_a_gate_a_location_goes_to_the_far_end_it_opens_it_to() {
        let cluster = crate::fixture::test_cluster();
        let receiving = cluster.with_role("receiving").name.as_str();
        let sending = cluster.with_role("sending").name.as_str();
        let gate = Opened(vec![
            ("Orders in", "sender-b"),
            ("Orders out", "receiver-b"),
        ]);
        let placements = [
            placement(Placed::Receive, "Orders in", receiving),
            placement(Placed::Send, "Orders out", sending),
            placement(Placed::Send, "Invoices out", sending),
        ];
        let far_ends = ["receiver-a".to_string(), "receiver-c".to_string()];
        let bound = bound(&placements, &far_ends, false, Some(&gate));
        let addresses: Vec<&str> = bound.iter().map(|(_, one)| one.address.as_str()).collect();
        assert_eq!(
            addresses,
            [
                "sftp://orders-in@sender-b:7422",
                "sftp://orders-out@receiver-b:7422",
                "sftp://invoices-out@receiver-c:7422",
            ]
        );
    }
}
