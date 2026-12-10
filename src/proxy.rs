//! `[proxy]`: the proxy IT names for a node in Xmip's own configuration,
//! and the reverse proxies and load balancers trusted in front of its
//! Receive Locations, declared once (ADR-0079).
//!
//! The owner, 2026-12-09: *Xmip may reach, but firewall and proxy settings
//! make the rules for reach of Xmip* — so the proxy a node reaches through
//! is the infrastructure's, read from the machine's settings, the
//! environment and the platform's own, and `reach` here only where IT
//! names one in Xmip's configuration instead; where it does, it comes first
//! (`proxy::settings::first`). Its login is a secret Xmip holds, named
//! here, never written here. Whom Xmip trusts in front of it is Xmip's to
//! declare: each trusted proxy by its addresses, names resolved as the
//! node starts, what it says of the far end, and where TLS ends.
//!
//! ```toml
//! [proxy]
//! reach = "http://proxy.example:3128"            # where IT names the node's proxy here
//! bypass = ["erp.internal.example", "10.0.0.0/8"]
//! user = "xmip"                                   # the proxy's login, where it asks one
//! secret = "proxy-login"                          # the secret holding its password
//!
//! [[proxy.trusted]]
//! name = "front door"
//! addresses = ["lb1.example", "192.0.2.0/28"]     # names resolved as the node starts
//! tells = "proxy-protocol"                        # forwarded, x-forwarded-for or proxy-protocol
//! tls = "xmip"                                    # where TLS ends: xmip or proxy
//! ```
//!
//! A table in the cluster's file is every node's; `[nodes.<name>.proxy]`
//! is one node's, over it.

use std::net::IpAddr;

use net::{Network, Tells};
use proxy::{Bypass, Ends, Proxy, Settings, Trusted, TrustedProxy};
use serde::{Deserialize, Serialize};

/// `[proxy]`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProxyConfiguration {
    /// The proxy every crossing of the node reaches through, where IT names
    /// it here: `http://host:port` or `socks5://host:port`, no login.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<String>,
    /// The far ends let past it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bypass: Vec<String>,
    /// Who the proxy is logged in to as, where it asks a login.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// The secret holding the login's password.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
    /// The reverse proxies and load balancers trusted in front of the
    /// node's Receive Locations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trusted: Vec<TrustedProxyConfiguration>,
}

/// One `[[proxy.trusted]]`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrustedProxyConfiguration {
    /// Its name, as a Report shows it and the environment names it.
    pub name: String,
    /// Where it connects from: names, addresses or networks.
    pub addresses: Vec<String>,
    /// What it says of the far end: `forwarded`, `x-forwarded-for` or
    /// `proxy-protocol`.
    pub tells: String,
    /// Where TLS from the far end ends: `xmip` or `proxy`.
    pub tls: String,
}

impl ProxyConfiguration {
    /// Every problem in it, each a sentence naming what is wrong; none
    /// where it reads. Never quotes a value that may hold a secret.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if let Err(problem) = self.settings() {
            problems.push(problem);
        }
        if let Some(Err(problem)) = self.secret.clone().map(xcore::SecretName::new) {
            problems.push(format!("[proxy] secret: {problem}"));
        }
        match (&self.user, &self.secret, &self.reach) {
            (Some(_), None, _) | (None, Some(_), _) => problems.push(
                "[proxy] names its login by both `user` and `secret`, the secret holding the \
                 password"
                    .to_string(),
            ),
            (Some(_), Some(_), None) => problems.push(
                "[proxy] names a login and no `reach`: the login is the proxy's `reach` names"
                    .to_string(),
            ),
            _ => {}
        }
        let mut named: Vec<&str> = Vec::new();
        for one in &self.trusted {
            let said = |why: &str| format!("[[proxy.trusted]] '{}' {why}", one.name);
            if one.name.trim().is_empty() {
                problems.push("a [[proxy.trusted]] names no `name`".to_string());
            } else if named.contains(&one.name.as_str()) {
                problems.push(said("is declared twice"));
            }
            named.push(&one.name);
            if one
                .addresses
                .iter()
                .all(|address| address.trim().is_empty())
            {
                problems.push(said("names no `addresses`"));
            }
            let (tells, tls) = (Tells::of(&one.tells), Ends::of(&one.tls));
            if tells.is_none() {
                problems.push(said(
                    "tells by neither forwarded, x-forwarded-for nor proxy-protocol",
                ));
            }
            if tls.is_none() {
                problems.push(said("ends TLS at neither xmip nor proxy"));
            }
            if matches!(tells, Some(Tells::Forwarded | Tells::XForwardedFor))
                && tls == Some(Ends::Xmip)
            {
                problems.push(said(
                    "writes an HTTP header, which it can only where TLS ends at it: tls = \
                     \"proxy\", or tells = \"proxy-protocol\"",
                ));
            }
        }
        problems
    }

    /// The settings `reach` and `bypass` say, with no login: the runtime
    /// adds the one its secret holds. None where `reach` names no proxy.
    ///
    /// # Errors
    /// Where `reach` is no proxy's URL, holds a login, or a bypass entry
    /// is none.
    pub fn settings(&self) -> Result<Option<Settings>, String> {
        let Some(reach) = &self.reach else {
            return Ok(None);
        };
        let proxy = Proxy::parse(reach).map_err(|failed| format!("[proxy] reach: {failed}"))?;
        if proxy.login().is_some() {
            return Err(
                "[proxy] reach writes a login into its URL; a login is `user` and the `secret` \
                 holding its password"
                    .to_string(),
            );
        }
        let bypass = Bypass::parse(&self.bypass.join(","))
            .map_err(|failed| format!("[proxy] bypass: {failed}"))?;
        Ok(Some(Settings::through(proxy, bypass)))
    }

    /// The trusted proxies, each name among their addresses resolved by
    /// `resolve`. A name that resolves to no address trusts nothing: a
    /// connection from wherever it would have named is accepted as from its
    /// far end, never told for, failing closed, and the node starts all the
    /// same, as it does on a computer of its own where the environment's
    /// names are not answered.
    ///
    /// # Errors
    /// Where a word is none ([`Self::problems`]).
    pub fn trusted(&self, resolve: impl Fn(&str) -> Vec<IpAddr>) -> Result<Trusted, String> {
        let mut proxies = Vec::new();
        for one in &self.trusted {
            let said = |why: String| format!("[[proxy.trusted]] '{}' {why}", one.name);
            let tells = Tells::of(&one.tells).ok_or_else(|| said("tells by no word".into()))?;
            let tls = Ends::of(&one.tls).ok_or_else(|| said("ends TLS nowhere".into()))?;
            let mut networks = Vec::new();
            for address in one.addresses.iter().map(|address| address.trim()) {
                if let Ok(network) = Network::parse(address) {
                    networks.push(network);
                    continue;
                }
                let resolved = resolve(address);
                networks.extend(
                    resolved
                        .iter()
                        .filter_map(|ip| Network::parse(&ip.to_string()).ok()),
                );
            }
            proxies.push(TrustedProxy {
                name: one.name.clone(),
                networks,
                tells,
                tls,
            });
        }
        Ok(Trusted::new(proxies))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> ProxyConfiguration {
        toml::from_str(text).expect(text)
    }

    #[test]
    fn a_proxy_its_bypass_and_its_trusted_proxies_are_read() {
        let configured = read(
            r#"
            reach = "http://proxy.example:3128"
            bypass = ["erp.internal.example", "10.0.0.0/8"]
            user = "xmip"
            secret = "proxy-login"
            [[trusted]]
            name = "front door"
            addresses = ["lb1.example", "192.0.2.0/28"]
            tells = "proxy-protocol"
            tls = "xmip"
            "#,
        );
        assert!(
            configured.problems().is_empty(),
            "{:?}",
            configured.problems()
        );
        let settings = configured.settings().expect("read").expect("a proxy");
        assert_eq!(
            settings.tunnel().map(Proxy::address).as_deref(),
            Some("proxy.example:3128")
        );
        assert_eq!(settings.bypass.entries().len(), 2);
        let resolve = |_: &str| vec!["198.51.100.7".parse().expect("an address")];
        let trusted = configured.trusted(resolve).expect("trusted");
        let at = trusted
            .at("198.51.100.7".parse().expect("lb1"))
            .expect("lb1");
        assert_eq!((at.tells, at.tls), (Tells::ProxyProtocol, Ends::Xmip));
        assert!(
            trusted
                .at("192.0.2.9".parse().expect("in the network"))
                .is_some()
        );
        let unresolved = configured
            .trusted(|_| Vec::new())
            .expect("a name trusts nothing");
        assert!(
            unresolved
                .at("198.51.100.7".parse().expect("lb1"))
                .is_none()
        );
        assert!(
            unresolved
                .at("192.0.2.9".parse().expect("in the network"))
                .is_some()
        );
    }

    #[test]
    fn each_problem_is_said_and_a_login_in_the_url_refused_unquoted() {
        let configured = read(
            r#"
            reach = "http://xmip:hunter2@proxy:3128"
            user = "xmip"
            secret = "a b"
            [[trusted]]
            name = "lb"
            addresses = []
            tells = "x-real-ip"
            tls = "both"
            [[trusted]]
            name = "lb"
            addresses = ["10.0.0.1"]
            tells = "forwarded"
            tls = "xmip"
            "#,
        );
        let problems = configured.problems().join("; ");
        for said in [
            "writes a login into its URL",
            "secret: 'a b' is no secret name",
            "declared twice",
            "names no `addresses`",
            "neither forwarded",
            "neither xmip nor proxy",
            "only where TLS ends at it",
        ] {
            assert!(problems.contains(said), "{said}: {problems}");
        }
        assert!(!problems.contains("hunter2"), "{problems}");
        let halved = read("reach = \"http://proxy:3128\"\nuser = \"xmip\"").problems();
        assert!(halved[0].contains("both `user` and `secret`"), "{halved:?}");
        let unreached = read("user = \"xmip\"\nsecret = \"proxy-login\"").problems();
        assert!(unreached[0].contains("no `reach`"), "{unreached:?}");
        assert_eq!(ProxyConfiguration::default().settings(), Ok(None));
    }
}
