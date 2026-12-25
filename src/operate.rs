//! `[operate]`: the node's operate listener (ADR-0067), where an operator
//! surface reads, follows and acts on the node over gRPC — from another
//! machine on TCP inside Xmip's mutual TLS (ADR-0014, amendment
//! 2026-10-12), and from its own on its local endpoint, a named pipe on
//! Windows and a Unix domain socket elsewhere (ADR-0014, amendment
//! 2026-10-13).
//!
//! The local endpoint always starts — decided by the owner, 2026-10-13:
//! *the local endpoint always starts, named `xmip-<node>` unless the
//! configuration names it* — so a node with no `[operate]` is operated on
//! its own machine at `xmip-<node>` and from nowhere else. `local` names
//! the endpoint otherwise; `listen` adds the network listener and takes
//! `certificate`, `key` and `anchors` with it:
//!
//! ```toml
//! [operate]
//! local = "xmip-node1"                # the local endpoint's name
//! listen = "0.0.0.0:7401"             # the node's address, the plane's port
//! certificate = "tls/node.pem"        # this node's chain, leaf first
//! key = "tls/node.key"                # its private key
//! anchors = "tls/cluster-anchor.pem"  # what a surface's certificate reaches
//! observers = ["CN=watch@example.org"]          # who watches
//! operators = ['EXAMPLE\jane', "CN=jane@example.org"]  # who also acts
//! developers = ["build.example.org"]            # who also builds
//! admit = ['EXAMPLE\xmip-operators']  # who else may open the local endpoint
//! group = "xmip-operators"            # on Unix, the socket's group; the node's own if left out
//! relay = ['EXAMPLE\xmip-web']        # who may act for a caller it vouches for
//! ```
//!
//! Installed nodes use an expiring membership snapshot (ADR-0009, amendment
//! 2026-12-25). Human name lists below are for isolated test listeners only.
//! In isolated mode each caller is listed by name (ADR-0009, amendment
//! 2026-11-07): `observers`, `operators` and `developers` each list the
//! callers that hold that role, on either listener — a certificate by its
//! subject or by an alternative name it carries, a DNS name or a user
//! principal name; an account on the local endpoint by the name the
//! operating system gives it, `DOMAIN\user` on Windows. A caller no list
//! names holds no role and is refused every call: proving who it is grants
//! nothing. A name listed under two roles is refused as the node starts.
//!
//! **Who may relay for a caller** (ADR-0009, amendments 2026-11-01 and
//! 2026-11-02): a web host takes its browsers' TLS, and the node, not the
//! host, decides who acts. Each identity `relay` names — an account on the
//! local endpoint, a certificate's subject on the network listener — may
//! hand the node a browser's handshake bound to the node's own fresh nonce,
//! which proves the browser held its key, to that relay's own listener; the
//! node verifies the browser's chain against `anchors` and its own
//! authentication gate before it holds the caller,
//! and act for that caller by the role the lists grant the caller; never by
//! the relay's own, which relaying adds nothing to. A relay that follows the
//! node — a web host does — is listed itself, as an Observer at least. `relay` takes `anchors`, also where
//! there is no `listen`. Nobody relays where it is left out.
//!
//! **Who may open the local endpoint** is the operating system's to
//! enforce and the configuration's to say (the owner, 2026-10-19: *local
//! callers are proven by the operating system*): the node's own account
//! and the machine's administrators — on Unix the superuser — always, and
//! each account or group `admit` names beside them; nobody else. A name
//! the system does not know is refused as the node starts. On Unix, where
//! `admit` names anyone, the socket is `0660` and belongs to `group`, the
//! node's own group where it is left out, so the file system lets only
//! that group's members connect and the node judges each against `admit`
//! after (the owner, 2026-10-21); an admitted account outside the group
//! is refused by the file system, and a group the system does not know, or
//! one the node's account is no member of, is refused as the node starts.
//! A tcp
//! connection is never one of them for coming over loopback: it presents
//! a certificate like any caller from another machine.
//!
//! A relative path is relative to the configuration file. The address is
//! the node's one address (ADR-0067 clause 1) and the port the operate
//! plane's own; no port is assumed. A local name is `\\.\pipe\<name>` on
//! Windows and elsewhere a socket in its node's folder, `xmip-node1` at
//! `/run/xmip/xmip-node1/xmip-node1.sock` on Linux and
//! `/var/run/xmip/xmip-node1/xmip-node1.sock` on macOS, the folder named as
//! the endpoint is, or in the folder `XMIP_RUNTIME_DIRECTORY` names for
//! a node no service manager started (ADR-0014, amendment 2026-11-15); a
//! name may change, the folder may not, and one that would leave it is
//! refused as the node starts (`xmip-core-runtime`'s `plane::local::place`).

use serde::{Deserialize, Serialize};

/// `[operate]`, as the document says it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperateConfiguration {
    /// The local endpoint's name; `xmip-<node>` where it is left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local: Option<String>,
    /// Where the network listener binds: `host:port`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listen: Option<String>,
    /// This node's PEM certificate chain, leaf first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certificate: Option<String>,
    /// Its PEM private key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The PEM anchors a surface's certificate must reach.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchors: Option<String>,
    /// The callers that hold the Observer role, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observers: Vec<String>,
    /// The callers that hold the Operator role, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub operators: Vec<String>,
    /// The callers that hold the Developer role, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub developers: Vec<String>,
    /// Monitoring node certificate names generated by slicing, never human membership.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub monitoring: Vec<String>,
    /// The accounts and groups the operating system lets open the local
    /// endpoint beside the node's own account and the machine's
    /// administrators; nobody else where it is left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub admit: Vec<String>,
    /// On Unix, the group the local endpoint's socket belongs to where
    /// `admit` names anyone, the socket then `0660`; the node's own group
    /// where it is left out. Windows admits by the pipe's security
    /// descriptor and reads it not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The identities that may act for a caller they vouch for, by the
    /// caller's own role; nobody where it is left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relay: Vec<String>,
}

/// The network listener's keys, all given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Network<'a> {
    /// `host:port`.
    pub listen: &'a str,
    /// The certificate chain's file.
    pub certificate: &'a str,
    /// The private key's file.
    pub key: &'a str,
    /// The anchors' file.
    pub anchors: &'a str,
}

impl OperateConfiguration {
    /// The network listener the table names, if it names one.
    ///
    /// # Errors
    ///
    /// `listen` without a key it takes, in words naming the key.
    pub fn network(&self) -> Result<Option<Network<'_>>, String> {
        let Some(listen) = self.listen.as_deref() else {
            return Ok(None);
        };
        Ok(Some(Network {
            listen,
            certificate: given(listen, "certificate", self.certificate.as_deref())?,
            key: given(listen, "key", self.key.as_deref())?,
            anchors: given(listen, "anchors", self.anchors.as_deref())?,
        }))
    }

    /// Who may relay and the anchors file their callers' certificates must
    /// reach, where `relay` names anyone.
    ///
    /// # Errors
    ///
    /// `relay` without `anchors`, in words naming the key.
    pub fn relaying(&self) -> Result<Option<(&[String], &str)>, String> {
        if self.relay.is_empty() {
            return Ok(None);
        }
        let anchors = self
            .anchors
            .as_deref()
            .ok_or_else(|| "[operate] relay needs anchors".to_string())?;
        Ok(Some((&self.relay, anchors)))
    }

    /// The callers each role's list names, least role first: `observers`,
    /// `operators`, `developers`.
    ///
    /// # Errors
    ///
    /// A name that is blank, or that two entries list — under two roles or
    /// twice under one, without regard to case — in words naming it.
    pub fn grants(&self) -> Result<[&[String]; 3], String> {
        let lists = [
            ("observers", &self.observers),
            ("operators", &self.operators),
            ("developers", &self.developers),
        ];
        let mut seen: Vec<(&str, &str)> = Vec::new();
        for (key, names) in lists {
            for name in names {
                let name = name.trim();
                if name.is_empty() {
                    return Err(format!("[operate] {key} lists a blank name"));
                }
                if let Some((first, _)) = seen.iter().find(|(_, s)| s.eq_ignore_ascii_case(name)) {
                    return Err(format!(
                        "[operate] lists '{name}' under {first} and {key}: one role a caller"
                    ));
                }
                seen.push((key, name));
            }
        }
        Ok([&self.observers, &self.operators, &self.developers])
    }
}

/// A key `listen` takes, or the refusal naming it.
fn given<'a>(listen: &str, key: &str, value: Option<&'a str>) -> Result<&'a str, String> {
    value.ok_or_else(|| format!("[operate] listen = \"{listen}\" needs {key}"))
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;

    #[test]
    fn a_key_it_does_not_know_is_refused_and_a_path_is_the_files() {
        let read: Result<OperateConfiguration, _> = toml::from_str(
            "listen = \"127.0.0.1:7401\"\ncertificate = \"c\"\nkey = \"k\"\nanchors = \"a\"\n",
        );
        assert_eq!(read.expect("read").grants(), Ok([&[][..], &[], &[]]));
        let wrong: Result<OperateConfiguration, _> = toml::from_str(
            "listen = \"x:1\"\ncertificate = \"c\"\nkey = \"k\"\nanchors = \"a\"\nport = 1\n",
        );
        assert_matches!(wrong, Err(_));
        // One role for every caller is no key at all.
        let single: Result<OperateConfiguration, _> = toml::from_str("role = \"operator\"\n");
        assert_matches!(single, Err(_));
    }

    #[test]
    fn each_role_lists_its_callers_and_a_caller_holds_one() {
        let listed: OperateConfiguration = toml::from_str(
            "observers = [\"CN=watch\"]\noperators = ['HOST\\jane', \"CN=jane\"]\n\
             developers = [\"build.example.org\"]\n",
        )
        .expect("read");
        let [observers, operators, developers] = listed.grants().expect("granted");
        assert_eq!(observers, ["CN=watch"]);
        assert_eq!(operators, ["HOST\\jane", "CN=jane"]);
        assert_eq!(developers, ["build.example.org"]);
        let twice: OperateConfiguration =
            toml::from_str("observers = [\"CN=jane\"]\noperators = [\"cn=JANE\"]\n").expect("read");
        assert_eq!(
            twice.grants(),
            Err(
                "[operate] lists 'cn=JANE' under observers and operators: one role a caller".into()
            )
        );
        let blank: OperateConfiguration = toml::from_str("operators = [\" \"]\n").expect("read");
        assert_matches!(blank.grants(), Err(_));
    }

    #[test]
    fn a_local_endpoint_stands_alone_and_listen_takes_its_keys() {
        let local: OperateConfiguration = toml::from_str("local = \"xmip-node\"\n").expect("read");
        assert_eq!(local.network(), Ok(None));
        // The local endpoint always starts: a table naming no listener is
        // who holds which role on it.
        let neither: OperateConfiguration =
            toml::from_str("operators = [\"CN=jane\"]\n").expect("read");
        assert_eq!(neither.network(), Ok(None));
        assert_eq!(
            neither.admit,
            [] as [String; 0],
            "nobody else where it says none"
        );
        let admitting: OperateConfiguration =
            toml::from_str("admit = ['EXAMPLE\\xmip-operators', \"xmip\"]\n").expect("read");
        assert_eq!(admitting.admit, ["EXAMPLE\\xmip-operators", "xmip"]);
        assert_eq!(admitting.group, None, "the node's own group");
        let grouped: OperateConfiguration =
            toml::from_str("admit = [\"alice\"]\ngroup = \"xmip-operators\"\n").expect("read");
        assert_eq!(grouped.group.as_deref(), Some("xmip-operators"));
        let short: OperateConfiguration =
            toml::from_str("listen = \"x:1\"\ncertificate = \"c\"\n").expect("read");
        assert_eq!(
            short.network(),
            Err("[operate] listen = \"x:1\" needs key".to_string())
        );
    }

    #[test]
    fn a_relay_takes_anchors_and_nobody_relays_where_it_names_none() {
        let none: OperateConfiguration =
            toml::from_str("operators = [\"CN=jane\"]\n").expect("read");
        assert_eq!(none.relaying(), Ok(None));
        let bare: OperateConfiguration = toml::from_str("relay = ['HOST\\web']\n").expect("read");
        assert_eq!(
            bare.relaying(),
            Err("[operate] relay needs anchors".to_string())
        );
        let named: OperateConfiguration =
            toml::from_str("relay = ['HOST\\web']\nanchors = \"a.pem\"\n").expect("read");
        let relay = ["HOST\\web".to_string()];
        assert_eq!(named.relaying(), Ok(Some((&relay[..], "a.pem"))));
    }
}
