use std::fmt;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::{Method, Request, header};
use http_body_util::Empty;
use hyper::client::conn::http1;
use hyper_util::rt::TokioIo;
use tokio::net::TcpStream;
use url::Position;

use super::CheckOutcome;
use crate::models::Monitor;
use crate::ssrf::{Resolver, SsrfError, SystemResolver, resolve_target, validate_target_with};

const USER_AGENT: &str = concat!("PulseWatch/", env!("CARGO_PKG_VERSION"), " (uptime monitor)");

/// Which addresses a check may connect to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NetworkPolicy {
    /// Public internet addresses only. This is what every real check uses.
    #[default]
    PublicOnly,
    /// Any address, including loopback and private ranges. **For tests only**: it turns
    /// the SSRF protection off, so a test can talk to a server on 127.0.0.1.
    AnyAddress,
}

/// What to check: the part of a monitor the checker needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckSpec {
    pub url: String,
    pub method: String,
    pub timeout_ms: i32,
    pub expected_status: i32,
}

impl From<&Monitor> for CheckSpec {
    fn from(monitor: &Monitor) -> Self {
        Self {
            url: monitor.url.clone(),
            method: monitor.method.clone(),
            timeout_ms: monitor.timeout_ms,
            expected_status: monitor.expected_status,
        }
    }
}

pub struct Checker<R = SystemResolver> {
    resolver: R,
    policy: NetworkPolicy,
}

impl Checker {
    /// A checker for real use: system DNS, public addresses only.
    pub fn new() -> Self {
        Self { resolver: SystemResolver, policy: NetworkPolicy::PublicOnly }
    }
}

impl Default for Checker {
    fn default() -> Self {
        Self::new()
    }
}

impl<R: Resolver> Checker<R> {
    pub fn with(resolver: R, policy: NetworkPolicy) -> Self {
        Self { resolver, policy }
    }

    /// Runs one check. It never fails: a problem becomes a down result with a message.
    ///
    /// The URL is validated again here, on every check, because DNS answers change after a
    /// monitor was saved. The connection goes to the addresses that were just validated,
    /// never to a second lookup of the name.
    pub async fn check(&self, spec: &CheckSpec) -> CheckOutcome {
        let started = Instant::now();
        let checked_at: laravel::time::Timestamp = laravel::now().into();
        let mut timings = Timings::default();
        let budget = Duration::from_millis(spec.timeout_ms.max(1) as u64);

        let result = tokio::time::timeout(budget, self.run(spec, started, &mut timings)).await;

        let (status_code, error) = match result {
            Ok(Ok(status)) => (Some(i32::from(status)), None),
            Ok(Err(error)) => (None, Some(error.to_string())),
            Err(_) => (None, Some(CheckError::TimedOut(spec.timeout_ms).to_string())),
        };

        let up = status_code == Some(spec.expected_status);
        let error_message = error.or_else(|| match status_code {
            Some(code) if !up => Some(format!("Expected status {}, got {code}.", spec.expected_status)),
            _ => None,
        });

        CheckOutcome {
            up,
            status_code,
            latency_ms: millis(started.elapsed()),
            dns_ms: timings.dns_ms,
            tcp_ms: timings.tcp_ms,
            tls_ms: timings.tls_ms,
            ttfb_ms: timings.ttfb_ms,
            error_message,
            checked_at,
        }
    }

    async fn run(&self, spec: &CheckSpec, started: Instant, timings: &mut Timings) -> Result<u16, CheckError> {
        let method: Method = spec.method.parse().map_err(|_| CheckError::BadMethod)?;

        // 1. DNS, and the SSRF check on every address it returns.
        let target = match self.policy {
            NetworkPolicy::PublicOnly => validate_target_with(&spec.url, &self.resolver).await,
            NetworkPolicy::AnyAddress => resolve_target(&spec.url, &self.resolver).await,
        }
        .map_err(CheckError::Target)?;
        timings.dns_ms = Some(millis(started.elapsed()));

        // 2. TCP, to one of the validated addresses.
        let connecting = Instant::now();
        let stream = connect(&target.addrs, target.port).await?;
        timings.tcp_ms = Some(millis(connecting.elapsed()));

        if target.url.scheme() == "https" {
            return Err(CheckError::HttpsNotSupported);
        }

        // 3. Send the request and wait for the status line and headers.
        let authority = &target.url[Position::BeforeHost..Position::AfterPort];
        let path = &target.url[Position::BeforePath..Position::AfterQuery];

        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, authority)
            .header(header::USER_AGENT, USER_AGENT)
            .header(header::ACCEPT, "*/*")
            .header(header::CONNECTION, "close")
            .body(Empty::<Bytes>::new())
            .map_err(|_| CheckError::BadRequest)?;

        let (mut sender, connection) = http1::handshake(TokioIo::new(stream)).await.map_err(CheckError::Http)?;
        let connection = tokio::spawn(connection);

        let requesting = Instant::now();
        let response = sender.send_request(request).await.map_err(CheckError::Http);
        timings.ttfb_ms = response.is_ok().then(|| millis(requesting.elapsed()));

        // The body is not needed. Dropping the connection closes the socket.
        connection.abort();

        Ok(response?.status().as_u16())
    }
}

#[derive(Debug, Default)]
struct Timings {
    dns_ms: Option<i32>,
    tcp_ms: Option<i32>,
    tls_ms: Option<i32>,
    ttfb_ms: Option<i32>,
}

/// Why a check could not get a status. The messages are safe to show to users.
#[derive(Debug)]
enum CheckError {
    BadMethod,
    BadRequest,
    Target(SsrfError),
    ConnectFailed(String),
    Http(hyper::Error),
    TimedOut(i32),
    HttpsNotSupported,
}

impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMethod => f.write_str("The HTTP method is not valid."),
            Self::BadRequest => f.write_str("The request could not be built."),
            Self::Target(SsrfError::UnresolvableHost | SsrfError::ForbiddenAddress(_)) => {
                f.write_str("The host does not point to a public address.")
            }
            Self::Target(error) => write!(f, "The URL {error}."),
            Self::ConnectFailed(reason) => write!(f, "Could not connect: {reason}."),
            Self::Http(error) if error.is_incomplete_message() => f.write_str("The server closed the connection without answering."),
            Self::Http(error) if error.is_parse() => f.write_str("The server sent a response that is not valid HTTP."),
            Self::Http(_) => f.write_str("The request failed."),
            Self::TimedOut(ms) => write!(f, "The check timed out after {ms} ms."),
            Self::HttpsNotSupported => f.write_str("HTTPS checks are not available yet."),
        }
    }
}

/// Tries each validated address in turn and returns the first connection that opens.
async fn connect(addrs: &[IpAddr], port: u16) -> Result<TcpStream, CheckError> {
    let mut last = None;

    for ip in addrs {
        match TcpStream::connect(SocketAddr::new(*ip, port)).await {
            Ok(stream) => {
                let _ = stream.set_nodelay(true);
                return Ok(stream);
            }
            Err(error) => last = Some(error),
        }
    }

    Err(CheckError::ConnectFailed(describe(last)))
}

/// A short reason that does not repeat the address that was tried.
fn describe(error: Option<io::Error>) -> String {
    match error.map(|error| error.kind()) {
        Some(io::ErrorKind::ConnectionRefused) => "connection refused".into(),
        Some(io::ErrorKind::TimedOut) => "connection timed out".into(),
        Some(io::ErrorKind::HostUnreachable | io::ErrorKind::NetworkUnreachable) => "host unreachable".into(),
        _ => "connection failed".into(),
    }
}

fn millis(duration: Duration) -> i32 {
    i32::try_from(duration.as_millis()).unwrap_or(i32::MAX)
}
