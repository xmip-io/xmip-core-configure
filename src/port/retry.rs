//! How long, and how many times, a send is tried again.

use serde::{Deserialize, Serialize};

/// `retry`: how often the active Send Location is tried again, and how long
/// after each failure.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Retry {
    pub attempts: u32,
    /// A duration: `250ms`, `5s`, `1m`, `1h`.
    pub backoff: String,
}
