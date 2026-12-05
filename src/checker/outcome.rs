use laravel::time::Timestamp;

/// The result of one check. It maps onto a `heartbeats` row.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckOutcome {
    /// Whether the target answered with the status the monitor expects.
    pub up: bool,
    pub status_code: Option<i32>,
    /// Total time of the check, from the start of the DNS lookup to the status line.
    pub latency_ms: i32,
    /// Phases that were never reached stay `None`, so a timeout still shows how far it got.
    pub dns_ms: Option<i32>,
    pub tcp_ms: Option<i32>,
    pub tls_ms: Option<i32>,
    pub ttfb_ms: Option<i32>,
    /// Why the check failed. Shown to users, so it never contains internal addresses.
    pub error_message: Option<String>,
    pub checked_at: Timestamp,
}
