use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use app::checker::{CheckSpec, Checker, NetworkPolicy};
use app::models::Monitor;
use app::ssrf::Resolver;
use laravel::testing::prelude::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// A tiny HTTP server for tests. It records every request it receives.
struct TestServer {
    addr: SocketAddr,
    requests: Arc<Mutex<Vec<String>>>,
}

impl TestServer {
    /// Answers every request with `response` after `delay`. `None` closes without answering.
    async fn start(response: Option<&'static str>, delay: Duration) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();

        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else { return };
                let seen = seen.clone();

                tokio::spawn(async move {
                    let mut head = Vec::new();
                    let mut buffer = [0u8; 1024];

                    while !head.windows(4).any(|window| window == b"\r\n\r\n") {
                        match socket.read(&mut buffer).await {
                            Ok(0) | Err(_) => return,
                            Ok(read) => head.extend_from_slice(&buffer[..read]),
                        }
                    }

                    seen.lock().unwrap().push(String::from_utf8_lossy(&head).into_owned());
                    tokio::time::sleep(delay).await;

                    if let Some(response) = response {
                        let _ = socket.write_all(response.as_bytes()).await;
                    }
                    let _ = socket.shutdown().await;
                });
            }
        });

        Self { addr, requests }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

const OK: &str = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";

fn spec(url: &str) -> CheckSpec {
    CheckSpec { url: url.to_string(), method: "GET".into(), timeout_ms: 5000, expected_status: 200 }
}

/// A checker that may talk to the test server on 127.0.0.1.
fn local() -> Checker {
    Checker::with(app::ssrf::SystemResolver, NetworkPolicy::AnyAddress)
}

#[derive(Default)]
struct FakeResolver(HashMap<&'static str, Vec<&'static str>>);

impl Resolver for FakeResolver {
    async fn resolve(&self, host: &str, _port: u16) -> io::Result<Vec<IpAddr>> {
        match self.0.get(host) {
            Some(answers) => Ok(answers.iter().map(|ip| ip.parse().unwrap()).collect()),
            None => Err(io::Error::new(io::ErrorKind::NotFound, "no such host")),
        }
    }
}

#[laravel::test]
async fn a_200_answer_is_up_and_every_phase_is_timed(_app: Application) {
    let server = TestServer::start(Some(OK), Duration::ZERO).await;

    let outcome = local().check(&spec(&server.url("/health"))).await;

    assert!(outcome.up, "{outcome:?}");
    assert_eq!(outcome.status_code, Some(200));
    assert_eq!(outcome.error_message, None);
    assert!(outcome.dns_ms.is_some() && outcome.tcp_ms.is_some() && outcome.ttfb_ms.is_some());
    assert_eq!(outcome.tls_ms, None, "plain HTTP has no TLS phase");
    assert!(outcome.latency_ms >= outcome.ttfb_ms.unwrap());
}

#[laravel::test]
async fn an_unexpected_status_is_down_with_a_clear_message(_app: Application) {
    let server = TestServer::start(Some("HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n"), Duration::ZERO).await;

    let outcome = local().check(&spec(&server.url("/"))).await;

    assert!(!outcome.up);
    assert_eq!(outcome.status_code, Some(503));
    assert_eq!(outcome.error_message.as_deref(), Some("Expected status 200, got 503."));
    assert!(outcome.ttfb_ms.is_some(), "the server did answer");
}

#[laravel::test]
async fn the_expected_status_can_be_something_else(_app: Application) {
    let server = TestServer::start(Some("HTTP/1.1 204 No Content\r\n\r\n"), Duration::ZERO).await;

    let outcome = local().check(&CheckSpec { expected_status: 204, ..spec(&server.url("/")) }).await;

    assert!(outcome.up, "{outcome:?}");
}

#[laravel::test]
async fn redirects_are_not_followed(_app: Application) {
    let server = TestServer::start(
        Some("HTTP/1.1 301 Moved Permanently\r\nLocation: http://169.254.169.254/\r\nContent-Length: 0\r\n\r\n"),
        Duration::ZERO,
    )
    .await;

    let outcome = local().check(&spec(&server.url("/"))).await;

    assert!(!outcome.up);
    assert_eq!(outcome.status_code, Some(301));
    assert_eq!(server.requests().len(), 1, "no second request was made");

    let outcome = local().check(&CheckSpec { expected_status: 301, ..spec(&server.url("/")) }).await;
    assert!(outcome.up, "a monitor may expect a redirect");
}

#[laravel::test]
async fn time_to_first_byte_reflects_a_slow_server(_app: Application) {
    let server = TestServer::start(Some(OK), Duration::from_millis(200)).await;

    let outcome = local().check(&spec(&server.url("/"))).await;

    assert!(outcome.up);
    assert!(outcome.ttfb_ms.unwrap() >= 200, "ttfb was {:?}", outcome.ttfb_ms);
    assert!(outcome.tcp_ms.unwrap() < 200, "connecting is fast, only the answer is slow");
    assert!(outcome.latency_ms >= 200);
}

#[laravel::test]
async fn a_server_that_is_too_slow_times_out_and_keeps_the_phases_it_reached(_app: Application) {
    let server = TestServer::start(Some(OK), Duration::from_secs(3)).await;
    let started = Instant::now();

    let outcome = local().check(&CheckSpec { timeout_ms: 300, ..spec(&server.url("/")) }).await;

    assert!(started.elapsed() < Duration::from_secs(2), "the check must not wait for the slow server");
    assert!(!outcome.up);
    assert_eq!(outcome.status_code, None);
    assert_eq!(outcome.error_message.as_deref(), Some("The check timed out after 300 ms."));
    assert!(outcome.dns_ms.is_some() && outcome.tcp_ms.is_some(), "it got as far as connecting");
    assert_eq!(outcome.ttfb_ms, None);
    assert!(outcome.latency_ms >= 300);
}

#[laravel::test]
async fn a_closed_port_is_reported_without_the_address(_app: Application) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let outcome = local().check(&spec(&format!("http://127.0.0.1:{port}/"))).await;

    assert!(!outcome.up);
    assert_eq!(outcome.status_code, None);
    assert_eq!(outcome.error_message.as_deref(), Some("Could not connect: connection refused."));
    assert!(outcome.dns_ms.is_some());
    assert_eq!(outcome.tcp_ms, None);
    assert_eq!(outcome.ttfb_ms, None);
}

#[laravel::test]
async fn a_server_that_hangs_up_is_reported(_app: Application) {
    let server = TestServer::start(None, Duration::ZERO).await;

    let outcome = local().check(&spec(&server.url("/"))).await;

    assert!(!outcome.up);
    assert_eq!(outcome.error_message.as_deref(), Some("The server closed the connection without answering."));
    assert_eq!(outcome.ttfb_ms, None);
}

#[laravel::test]
async fn a_server_that_sends_garbage_is_reported(_app: Application) {
    let server = TestServer::start(Some("this is not http\r\n\r\n"), Duration::ZERO).await;

    let outcome = local().check(&spec(&server.url("/"))).await;

    assert!(!outcome.up);
    assert_eq!(outcome.error_message.as_deref(), Some("The server sent a response that is not valid HTTP."));
}

#[laravel::test]
async fn the_request_has_the_right_method_path_host_and_headers(_app: Application) {
    let server = TestServer::start(Some(OK), Duration::ZERO).await;
    // "app.test" resolves to the test server: the connection must go to the resolved address,
    // while the Host header keeps the name from the URL.
    let resolver = FakeResolver(HashMap::from([("app.test", vec!["127.0.0.1"])]));
    let checker = Checker::with(resolver, NetworkPolicy::AnyAddress);
    let url = format!("http://app.test:{}/health?x=1&y=2", server.addr.port());

    let outcome = checker.check(&CheckSpec { method: "HEAD".into(), ..spec(&url) }).await;

    assert!(outcome.up, "{outcome:?}");
    let request = server.requests().remove(0).to_lowercase();
    assert!(request.starts_with("head /health?x=1&y=2 http/1.1\r\n"), "{request}");
    assert!(request.contains(&format!("host: app.test:{}\r\n", server.addr.port())), "{request}");
    assert!(request.contains("user-agent: pulsewatch/"), "{request}");
    assert!(request.contains("connection: close\r\n"), "{request}");
}

#[laravel::test]
async fn the_default_checker_refuses_private_targets_and_never_connects(_app: Application) {
    let server = TestServer::start(Some(OK), Duration::ZERO).await;
    let port = server.addr.port();

    for url in [
        format!("http://127.0.0.1:{port}/"),
        format!("http://localhost:{port}/"),
        format!("http://2130706433:{port}/"),
        format!("http://[::1]:{port}/"),
    ] {
        let outcome = Checker::new().check(&spec(&url)).await;

        assert!(!outcome.up, "{url}");
        assert_eq!(outcome.status_code, None);
        assert_eq!(outcome.error_message.as_deref(), Some("The host does not point to a public address."), "{url}");
        assert_eq!(outcome.tcp_ms, None, "{url}: no connection may be attempted");
    }

    assert!(server.requests().is_empty(), "the server must never have been reached");
}

#[laravel::test]
async fn a_name_that_resolves_to_a_private_address_is_refused(_app: Application) {
    let server = TestServer::start(Some(OK), Duration::ZERO).await;
    let resolver = FakeResolver(HashMap::from([
        ("rebind.test", vec!["93.184.216.34", "127.0.0.1"]),
        ("metadata.test", vec!["169.254.169.254"]),
    ]));
    let checker = Checker::with(resolver, NetworkPolicy::PublicOnly);

    for host in ["rebind.test", "metadata.test", "unknown.test"] {
        let outcome = checker.check(&spec(&format!("http://{host}:{}/", server.addr.port()))).await;

        assert!(!outcome.up, "{host}");
        assert_eq!(outcome.error_message.as_deref(), Some("The host does not point to a public address."), "{host}");
        assert_eq!(outcome.tcp_ms, None, "{host}");
    }

    assert!(server.requests().is_empty());
}

#[laravel::test]
async fn bad_urls_are_reported_as_failed_checks_not_panics(_app: Application) {
    for (url, message) in [
        ("file:///etc/passwd", "The URL must start with http:// or https://."),
        ("not a url", "The URL must be a valid URL."),
        ("http://user:pw@example.com/", "The URL must not contain a username or password."),
    ] {
        let outcome = Checker::new().check(&spec(url)).await;

        assert!(!outcome.up, "{url}");
        assert_eq!(outcome.error_message.as_deref(), Some(message), "{url}");
    }
}

#[laravel::test]
async fn an_invalid_method_is_a_failed_check(_app: Application) {
    let outcome = Checker::new().check(&CheckSpec { method: "NOT A METHOD".into(), ..spec("http://example.com/") }).await;

    assert!(!outcome.up);
    assert_eq!(outcome.error_message.as_deref(), Some("The HTTP method is not valid."));
}

#[laravel::test]
async fn https_is_not_available_yet(_app: Application) {
    let server = TestServer::start(Some(OK), Duration::ZERO).await;

    let outcome = local().check(&spec(&format!("https://{}/", server.addr))).await;

    assert!(!outcome.up);
    assert_eq!(outcome.error_message.as_deref(), Some("HTTPS checks are not available yet."));
}

#[laravel::test]
async fn a_spec_is_built_from_a_monitor(_app: Application) -> laravel::Result<()> {
    use laravel::model::create;

    let monitor = create!(Monitor::factory() {
        url: "https://example.com/up",
        method: "HEAD",
        timeout_ms: 2500,
        expected_status: 204,
    })
    .await?;

    assert_eq!(
        CheckSpec::from(&monitor),
        CheckSpec { url: "https://example.com/up".into(), method: "HEAD".into(), timeout_ms: 2500, expected_status: 204 }
    );

    Ok(())
}
