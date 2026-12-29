//! What is wrong with an Application's Receive Locations and Send Ports as
//! designed, one sentence each.

use super::{
    ALLOW_LARGE_MESSAGE, DesignedReceiveLocation, DesignedReceivePort, DesignedSendPort, receive,
};

/// What is wrong with the Receive Locations of `application` at its
/// `receive_ports`, one sentence each.
pub(crate) fn receive_problems(
    application: &str,
    receive_ports: &[DesignedReceivePort],
    locations: &[DesignedReceiveLocation],
    problems: &mut Vec<String>,
) {
    receive::check(application, receive_ports, locations, problems);
    for location in locations {
        let name = &location.name;
        match &location.receive_port {
            None => problems.push(format!(
                "the Receive Location '{name}' of '{application}' names no receive_port"
            )),
            Some(port) => match receive_ports.iter().find(|declared| &declared.name == port) {
                None => problems.push(format!(
                    "the Receive Location '{name}' of '{application}' names the Receive Port \
                     '{port}', which the Application does not declare"
                )),
                Some(declared) if location.allow_large_message && !declared.allow_large_message => {
                    problems.push(format!(
                        "the Receive Location '{name}' of '{application}' takes large Messages \
                         and its Receive Port '{port}' does not; set {ALLOW_LARGE_MESSAGE} on \
                         both, or on neither"
                    ));
                }
                Some(_) => {}
            },
        }
        if location.depth.is_none() {
            problems.push(format!(
                "the Receive Location '{name}' of '{application}' states no depth \
                 (transfer, light or context)"
            ));
        }
    }
}

/// What is wrong with the policy of each of `application`'s Send Ports.
pub(crate) fn send_problems(
    application: &str,
    ports: &[DesignedSendPort],
    problems: &mut Vec<String>,
) {
    for port in ports {
        let name = &port.name;
        if let Some(retry) = &port.retry {
            if retry.attempts == 0 {
                problems.push(format!(
                    "the Send Port '{name}' of '{application}' retries 0 attempts; leave retry \
                     out to try once"
                ));
            }
            if let Err(error) = xcore::settings::duration(&retry.backoff) {
                problems.push(format!(
                    "the retry backoff of the Send Port '{name}' of '{application}': {error}"
                ));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for location in &port.send_locations {
            if location.trim().is_empty() || !seen.insert(location.as_str()) {
                problems.push(format!(
                    "the Send Port '{name}' of '{application}' names the Send Location \
                     '{location}' empty or twice"
                ));
            }
        }
    }
}
