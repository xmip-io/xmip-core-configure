//! Where each piece of work a cluster's file designs runs, as the file says
//! it: on the nodes its bindings name, where the file binds its work by
//! hand, or where the one placement over every node it declares puts it
//! ([`super::placing`]), which is what an environment that writes no binding
//! by hand runs (ADR-0056, amendment 2026-11-24). What the Reports that read
//! a cluster whole read it by (ADR-0072, amendment 2026-12-09): which node
//! takes each Receive Location and Send Port, which run each Work Process,
//! and which work no node takes, with why.

use serde::Deserialize;

use crate::binding::{ApplicationBinding, BoundLocation};
use crate::{ConfiguredLocation, XmipApplication, cluster, section};

use super::refused::{self, Refused, Untaken};
use super::{Placed, Placement, placing};

/// One piece of work on one node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    pub placement: Placement,
    /// The Location it is bound as, where the file binds it by hand: its
    /// address, the secret it names, its Party and what it accepts. None
    /// where it is placed, its binding written as it is deployed, and for a
    /// Work Process, which is bound by its name and node alone.
    pub bound: Option<ConfiguredLocation>,
}

/// Where a cluster's work runs, and the work no node takes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Runs {
    /// Each piece of work on each node that takes it, each Application's
    /// Receive Locations, then its Send Ports, then its Work Processes.
    pub running: Vec<Running>,
    /// Each sentence refusing work no node satisfies, with that work.
    pub refused: Refused,
    /// Whether the file binds its work by hand; placed where it does not.
    pub bound: bool,
}

impl Runs {
    /// The nodes the work `name` of `application`, in `placed`'s list, runs
    /// on, in the order held.
    #[must_use]
    pub fn nodes(&self, placed: Placed, application: &str, name: &str) -> Vec<&str> {
        self.running
            .iter()
            .map(|running| &running.placement)
            .filter(|one| one.placed == placed && one.application == application)
            .filter(|one| one.name == name)
            .map(|one| one.node.as_str())
            .collect()
    }

    /// Every piece of work on `node`, in the order held.
    pub fn on<'r>(&'r self, node: &'r str) -> impl Iterator<Item = &'r Running> {
        self.running
            .iter()
            .filter(move |running| running.placement.node == node)
    }
}

/// The bindings a cluster's file writes, `[[applications]]`, each naming
/// the node that takes each piece of work it binds.
#[derive(Deserialize)]
struct Bindings {
    #[serde(default)]
    applications: Vec<ApplicationBinding>,
}

/// Where the work of the cluster's file `cluster` runs: the bindings it
/// writes, where it writes any; else the placement over every node it
/// declares.
///
/// # Errors
/// Where the file does not read, or its Applications or bindings do not.
pub fn runs(cluster: &str) -> Result<Runs, String> {
    let written: Bindings = toml::from_str(cluster).map_err(|error| error.to_string())?;
    if !written.applications.is_empty() {
        let designs = section::applications(cluster)?;
        let running: Vec<Running> = written
            .applications
            .iter()
            .flat_map(|binding| bound(binding, &designs))
            .collect();
        if !running.is_empty() {
            return Ok(Runs {
                running,
                refused: Vec::new(),
                bound: true,
            });
        }
    }
    let nodes = cluster::capabilities(cluster)?;
    let (placed, refused) = placing(cluster, &nodes)?;
    let running = placed
        .into_iter()
        .map(|placement| Running {
            placement,
            bound: None,
        })
        .collect();
    Ok(Runs {
        running,
        refused,
        bound: false,
    })
}

/// The work `runs` has on a node its binding names that does not satisfy
/// what the work requires, as the placement would refuse it there: it runs
/// where it is bound, on a node declared for something else. Empty where no
/// binding names a node, since the placement gives work to none of those.
///
/// # Errors
/// As [`runs`].
pub fn unfit(cluster: &str, runs: &Runs) -> Result<Refused, String> {
    let mut found = Vec::new();
    if !runs.bound {
        return Ok(found);
    }
    let nodes = cluster::capabilities(cluster)?;
    let designs = section::applications(cluster)?;
    for Placement {
        placed,
        application,
        name,
        node,
        ..
    } in runs.running.iter().map(|one| &one.placement)
    {
        let design = designs.iter().find(|one| one.name == *application);
        let node = nodes.iter().find(|(known, _)| known == node);
        let (Some(design), Some(node)) = (design, node) else {
            continue;
        };
        let requires = match placed {
            Placed::Receive => {
                let mut every = design.receive_locations.iter();
                every.find(|one| one.name == *name).map(|one| &one.requires)
            }
            Placed::Send => {
                let mut every = design.send_ports.iter();
                every.find(|one| one.name == *name).map(|one| &one.requires)
            }
            Placed::Process => {
                let mut every = design.work_processes.iter();
                every.find(|one| one.name == *name).map(|one| &one.requires)
            }
        };
        let Some(requires) = requires else { continue };
        let refused = design
            .requirement(*placed, name, requires)
            .and_then(|requirement| {
                xcluster::every(requirement, std::slice::from_ref(node))
                    .map(|_| ())
                    .map_err(|unplaced| unplaced.to_string())
            });
        if let Err(sentence) = refused {
            let work = Untaken {
                placed: *placed,
                application: application.clone(),
                name: name.clone(),
            };
            refused::refuse(&mut found, sentence, work);
        }
    }
    Ok(found)
}

/// What one binding binds: its Receive Locations, each with the Receive
/// Port `designs` give it, its Send Ports and its Work Processes, each on
/// the node it names.
fn bound(binding: &ApplicationBinding, designs: &[XmipApplication]) -> Vec<Running> {
    let located = |placed: Placed, one: &BoundLocation, port: Option<String>| Running {
        placement: Placement {
            placed,
            application: binding.name.clone(),
            name: one.location.name.clone(),
            node: one.node.clone(),
            port,
        },
        bound: Some(one.location.clone()),
    };
    let receives = binding.receive_locations.iter().map(|one| {
        let designed = port(designs, &binding.name, &one.location.name);
        located(Placed::Receive, one, designed)
    });
    let sends = binding
        .send_ports
        .iter()
        .map(|one| located(Placed::Send, one, None));
    let processes = binding.work_processes.iter().map(|one| Running {
        placement: Placement {
            placed: Placed::Process,
            application: binding.name.clone(),
            name: one.name.clone(),
            node: one.node.clone(),
            port: None,
        },
        bound: None,
    });
    receives.chain(sends).chain(processes).collect()
}

/// The Receive Port the design of `application` in `designs` names for its
/// Receive Location `name`, as a placement holds it (ADR-0027, amendment
/// 2026-12-09); None where it names none.
fn port(designs: &[XmipApplication], application: &str, name: &str) -> Option<String> {
    designs
        .iter()
        .filter(|design| design.name == application)
        .flat_map(|design| &design.receive_locations)
        .find(|location| location.name == name)
        .and_then(|location| location.receive_port.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::test_cluster;

    /// The Reference Environment binds nothing by hand, so its work runs
    /// where the one placement puts it.
    #[test]
    fn a_file_binding_nothing_runs_where_the_placement_puts_its_work() {
        let cluster = test_cluster();
        let runs = runs(&cluster.text).expect("reads");
        assert!(!runs.bound);
        assert!(runs.refused.is_empty(), "{:?}", runs.refused);
        let nodes = cluster::capabilities(&cluster.text).expect("reads");
        let placed = super::super::placements(&cluster.text, &nodes).expect("placed");
        let held: Vec<&Placement> = runs.running.iter().map(|one| &one.placement).collect();
        assert_eq!(held, placed.iter().collect::<Vec<_>>(), "the one placement");
        let first = &placed[0];
        assert_eq!(
            runs.nodes(first.placed, &first.application, &first.name),
            [first.node.as_str()]
        );
        assert!(runs.running.iter().all(|one| one.bound.is_none()));
        assert!(runs.on(&first.node).any(|one| one.placement == *first));
    }

    /// Work bound by hand runs where its binding says, with the Location it
    /// is bound as; work no node satisfies is refused beside what is placed.
    #[test]
    fn work_bound_by_hand_runs_on_its_binding_s_node() {
        let cluster = test_cluster();
        let [one, two] = [0, 1].map(|place| cluster.node(place).name.clone());
        let design = "[[xmip_applications]]\nname = \"Orders\"\n\
                      [[xmip_applications.receive_ports]]\nname = \"In\"\n\
                      [[xmip_applications.receive_locations]]\nname = \"From A\"\n\
                      receive_port = \"In\"\ndepth = \"light\"\n\
                      [[xmip_applications.work_processes]]\nname = \"Confirm\"\n";
        let text = format!(
            "[nodes.{one}]\nroles = \"receiving\"\n[nodes.{two}]\nroles = \"work-processing\"\n\
             {design}[[applications]]\nname = \"Orders\"\n\
             [[applications.receive_locations]]\nname = \"From A\"\nnode = \"{one}\"\n\
             address = \"/in\"\nsecret = \"drop\"\n\
             [[applications.work_processes]]\nname = \"Confirm\"\nnode = \"{two}\"\n"
        );
        let runs = runs(&text).expect("reads");
        assert!(runs.bound);
        assert_eq!(
            runs.nodes(Placed::Receive, "Orders", "From A"),
            [one.as_str()]
        );
        assert_eq!(
            runs.nodes(Placed::Process, "Orders", "Confirm"),
            [two.as_str()]
        );
        let bound = runs.running[0].bound.as_ref().expect("bound");
        assert_eq!(bound.secret.as_deref(), Some("drop"));
        assert_eq!(runs.running[0].placement.port.as_deref(), Some("In"));

        assert_eq!(unfit(&text, &runs).expect("reads"), Vec::new());

        let elsewhere = text.replace("roles = \"work-processing\"", "roles = \"sending\"");
        let runs = super::runs(&elsewhere).expect("reads");
        let refused = unfit(&elsewhere, &runs).expect("reads");
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(refused[0].0.contains(&two), "{refused:?}");
        assert_eq!(refused[0].1[0].name, "Confirm");

        let unplaced = format!("[nodes.{one}]\nroles = \"receiving\"\n{design}");
        let runs = super::runs(&unplaced).expect("reads");
        assert_eq!(
            runs.nodes(Placed::Receive, "Orders", "From A"),
            [one.as_str()]
        );
        assert_eq!(runs.refused.len(), 1);
        assert_eq!(
            runs.refused[0].1[0].said(),
            "the Work Process 'Confirm' of 'Orders'"
        );
    }
}
