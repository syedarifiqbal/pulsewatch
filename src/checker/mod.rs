//! Runs one uptime check against a monitor's URL and reports how it went.
//!
//! Every check opens a fresh connection and times each phase on its own (DNS, TCP,
//! TLS, time to first byte). Reusing pooled connections would skip those phases and
//! hide the numbers a monitor exists to show.

mod http;
mod outcome;

pub use http::{Checker, CheckSpec, NetworkPolicy};
pub use outcome::CheckOutcome;
