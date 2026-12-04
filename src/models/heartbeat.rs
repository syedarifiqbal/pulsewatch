use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Heartbeat {
    pub id: i64,
    pub monitor_id: i64,
    pub status_code: Option<i32>,
    pub latency_ms: Option<i32>,
    pub dns_ms: Option<i32>,
    pub tcp_ms: Option<i32>,
    pub tls_ms: Option<i32>,
    pub ttfb_ms: Option<i32>,
    pub error_message: Option<String>,
    pub checked_at: Timestamp,
}
