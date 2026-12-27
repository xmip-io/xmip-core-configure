//! How much a Receive Location takes in a span of time, and how long it
//! remembers what it took (open problem 698).

use std::time::Duration;

use serde::{Deserialize, Serialize};
use xcore::settings::duration;

/// `limits`: what one Receive Location takes each second, and how long the
/// receipt of an arrival is kept. Each key is changed alone; one left out is
/// its default, so no Location is without a limit.
///
/// **A limit slows, it never refuses.** Bytes are counted as they pass, so a
/// Stream of any length is taken without being held whole: past the limit
/// the Location reads no further until the second has room, and its far end
/// is held back by its own connection.
///
/// ```toml
/// [receive_locations.limits]
/// messages_per_second = 1000
/// bytes_per_second    = 100000000
/// receipts_kept       = "24h"
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiveLimits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub messages_per_second: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes_per_second: Option<u64>,
    /// A number and its unit, as every configured duration is written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipts_kept: Option<String>,
}

impl ReceiveLimits {
    /// The key a Location gives its limits under.
    pub const KEY: &'static str = "limits";
    /// The settings, by the names the configuration writes and a health
    /// reason tells an operator to raise.
    pub const MESSAGES: &'static str = "messages_per_second";
    pub const BYTES: &'static str = "bytes_per_second";
    pub const RECEIPTS: &'static str = "receipts_kept";

    /// The Messages a second where the Location says none.
    pub const DEFAULT_MESSAGES: u64 = 1_000;
    /// The bytes a second where the Location says none: 100 MB.
    pub const DEFAULT_BYTES: u64 = 100_000_000;
    /// How long a receipt is kept where the Location says nothing.
    pub const DEFAULT_RECEIPTS: Duration = Duration::from_hours(24);

    /// What the table means, in the words an editor shows beside it.
    pub(crate) const MEANING: &'static str = "What the Receive Location takes each second, \
         messages_per_second (1000) and bytes_per_second (100000000), and how long it keeps the \
         receipt that tells a repeated arrival, receipts_kept (\"24h\"). Past a limit it reads \
         more slowly and refuses nothing.";

    /// Whether the Location says nothing of its own.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.messages_per_second.is_none()
            && self.bytes_per_second.is_none()
            && self.receipts_kept.is_none()
    }

    #[must_use]
    pub fn messages_per_second(&self) -> u64 {
        self.messages_per_second.unwrap_or(Self::DEFAULT_MESSAGES)
    }

    #[must_use]
    pub fn bytes_per_second(&self) -> u64 {
        self.bytes_per_second.unwrap_or(Self::DEFAULT_BYTES)
    }

    /// How long the receipt of an arrival is kept. A text
    /// [`ReceiveLimits::problems`] refuses is the default, for no node
    /// starts on it.
    #[must_use]
    pub fn receipts_kept(&self) -> Duration {
        self.receipts_kept
            .as_deref()
            .and_then(|text| duration(text).ok())
            .unwrap_or(Self::DEFAULT_RECEIPTS)
    }

    /// What is wrong with them, one sentence each naming its setting.
    pub(crate) fn problems(&self) -> impl Iterator<Item = String> {
        let none = |key, value: Option<u64>| {
            (value == Some(0)).then(|| format!("limits.{key} is 0, and nothing would be taken"))
        };
        let kept = self.receipts_kept.as_deref().and_then(|text| {
            let key = Self::RECEIPTS;
            match duration(text) {
                Ok(kept) if kept.is_zero() => {
                    Some(format!("limits.{key} is 0, and no repeat would be known"))
                }
                Ok(_) => None,
                Err(why) => Some(format!("limits.{key}: {why}")),
            }
        });
        [
            none(Self::MESSAGES, self.messages_per_second),
            none(Self::BYTES, self.bytes_per_second),
            kept,
        ]
        .into_iter()
        .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> ReceiveLimits {
        toml::from_str(text).expect("reads")
    }

    #[test]
    fn a_location_that_says_nothing_has_every_default() {
        let limits = read("");
        assert!(limits.is_empty());
        assert_eq!(limits.messages_per_second(), 1_000);
        assert_eq!(limits.bytes_per_second(), 100_000_000);
        assert_eq!(limits.receipts_kept(), Duration::from_hours(24));
        assert_eq!(limits.problems().count(), 0);
    }

    #[test]
    fn each_is_changed_alone() {
        let limits = read("messages_per_second = 5\nreceipts_kept = \"168h\"\n");
        assert_eq!(limits.messages_per_second(), 5);
        assert_eq!(limits.bytes_per_second(), ReceiveLimits::DEFAULT_BYTES);
        assert_eq!(limits.receipts_kept(), Duration::from_hours(168));
    }

    #[test]
    fn nothing_a_second_and_no_time_at_all_are_refused_by_name() {
        let limits =
            read("messages_per_second = 0\nbytes_per_second = 0\nreceipts_kept = \"0s\"\n");
        let problems: Vec<String> = limits.problems().collect();
        assert_eq!(problems.len(), 3, "{problems:?}");
        for (problem, key) in problems.iter().zip([
            ReceiveLimits::MESSAGES,
            ReceiveLimits::BYTES,
            ReceiveLimits::RECEIPTS,
        ]) {
            assert!(problem.starts_with(&format!("limits.{key} ")), "{problem}");
        }
        assert_eq!(read("receipts_kept = \"soon\"").problems().count(), 1);
        assert!(toml::from_str::<ReceiveLimits>("messages = 5").is_err());
    }
}
