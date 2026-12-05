use std::collections::HashMap;
use std::io;
use std::net::IpAddr;

use app::ssrf::{Resolver, SsrfError, validate_target, validate_target_with};

/// A resolver with fixed answers, so tests never touch the network.
#[derive(Default)]
struct FakeResolver(HashMap<&'static str, Vec<&'static str>>);

impl FakeResolver {
    fn with(mut self, host: &'static str, answers: &[&'static str]) -> Self {
        self.0.insert(host, answers.to_vec());
        self
    }
}

impl Resolver for FakeResolver {
    async fn resolve(&self, host: &str, _port: u16) -> io::Result<Vec<IpAddr>> {
        match self.0.get(host) {
            Some(answers) => Ok(answers.iter().map(|ip| ip.parse().unwrap()).collect()),
            None => Err(io::Error::new(io::ErrorKind::NotFound, "no such host")),
        }
    }
}

fn dns() -> FakeResolver {
    FakeResolver::default()
        .with("example.com", &["93.184.216.34"])
        .with("dual.example.com", &["93.184.216.34", "2606:4700:4700::1111"])
        .with("internal.example.com", &["10.0.0.5"])
        .with("rebind.example.com", &["93.184.216.34", "169.254.169.254"])
        .with("metadata.example.com", &["169.254.169.254"])
        .with("v6-loopback.example.com", &["::1"])
        .with("mapped.example.com", &["::ffff:127.0.0.1"])
        .with("empty.example.com", &[])
}

async fn check(url: &str) -> Result<app::ssrf::SafeTarget, SsrfError> {
    validate_target_with(url, &dns()).await
}

#[tokio::test]
async fn a_public_https_url_is_accepted_with_its_pinned_addresses() {
    let target = check("https://example.com/health?x=1").await.unwrap();

    assert_eq!(target.host, "example.com");
    assert_eq!(target.port, 443);
    assert_eq!(target.addrs, vec!["93.184.216.34".parse::<IpAddr>().unwrap()]);
    assert_eq!(target.url.path(), "/health");
}

#[tokio::test]
async fn http_uses_port_80_and_an_explicit_port_is_kept() {
    assert_eq!(check("http://example.com").await.unwrap().port, 80);
    assert_eq!(check("http://example.com:8080/").await.unwrap().port, 8080);
}

#[tokio::test]
async fn all_addresses_of_a_dual_stack_host_are_returned() {
    assert_eq!(check("https://dual.example.com").await.unwrap().addrs.len(), 2);
}

#[tokio::test]
async fn public_ip_literals_are_accepted() {
    assert!(check("https://93.184.216.34/").await.is_ok());
    assert!(check("https://[2606:4700:4700::1111]/").await.is_ok());
}

#[tokio::test]
async fn private_ip_literals_are_rejected() {
    for url in [
        "http://127.0.0.1/",
        "http://10.0.0.1/",
        "http://192.168.1.1:8080/",
        "http://172.16.0.1/",
        "http://169.254.169.254/latest/meta-data/",
        "http://0.0.0.0/",
        "http://[::1]/",
        "http://[::ffff:127.0.0.1]/",
        "http://[fe80::1]/",
        "http://[fd00::1]/",
    ] {
        assert!(
            matches!(check(url).await, Err(SsrfError::ForbiddenAddress(_))),
            "{url} should be forbidden"
        );
    }
}

#[tokio::test]
async fn tricky_ipv4_spellings_are_caught() {
    // The URL parser turns all of these into 127.0.0.1 or 169.254.169.254.
    for url in [
        "http://2130706433/",          // decimal
        "http://0x7f000001/",          // hex
        "http://0x7f.0.0.1/",          // dotted hex
        "http://0177.0.0.1/",          // octal
        "http://127.1/",               // short form
        "http://127.0.1/",
        "http://2852039166/",          // 169.254.169.254 as decimal
        "http://0xa9fea9fe/",
    ] {
        assert!(
            matches!(check(url).await, Err(SsrfError::ForbiddenAddress(_))),
            "{url} should be forbidden"
        );
    }
}

#[tokio::test]
async fn names_that_resolve_to_private_addresses_are_rejected() {
    for url in [
        "http://internal.example.com/",
        "http://metadata.example.com/",
        "http://v6-loopback.example.com/",
        "http://mapped.example.com/",
    ] {
        assert!(
            matches!(check(url).await, Err(SsrfError::ForbiddenAddress(_))),
            "{url} should be forbidden"
        );
    }
}

#[tokio::test]
async fn one_private_answer_among_public_ones_is_enough_to_reject() {
    assert_eq!(
        check("http://rebind.example.com/").await,
        Err(SsrfError::ForbiddenAddress("169.254.169.254".parse().unwrap()))
    );
}

#[tokio::test]
async fn unknown_and_empty_resolutions_are_rejected() {
    assert_eq!(check("http://nope.example.com/").await, Err(SsrfError::UnresolvableHost));
    assert_eq!(check("http://empty.example.com/").await, Err(SsrfError::UnresolvableHost));
}

#[tokio::test]
async fn only_http_and_https_are_allowed() {
    for url in [
        "ftp://example.com/",
        "file:///etc/passwd",
        "gopher://example.com/",
        "javascript:alert(1)",
        "data:text/plain,hi",
        "ws://example.com/",
    ] {
        assert_eq!(check(url).await, Err(SsrfError::UnsupportedScheme), "{url}");
    }
}

#[tokio::test]
async fn credentials_in_the_url_are_rejected() {
    assert_eq!(check("http://user:pass@example.com/").await, Err(SsrfError::CredentialsNotAllowed));
    assert_eq!(check("http://user@example.com/").await, Err(SsrfError::CredentialsNotAllowed));
}

#[tokio::test]
async fn a_userinfo_trick_cannot_hide_the_real_host() {
    // The real host is 127.0.0.1; "example.com" is just the username.
    assert_eq!(
        check("http://example.com@127.0.0.1/").await,
        Err(SsrfError::CredentialsNotAllowed)
    );
}

#[tokio::test]
async fn garbage_and_oversized_urls_are_rejected() {
    assert_eq!(check("").await, Err(SsrfError::InvalidUrl));
    assert_eq!(check("not a url").await, Err(SsrfError::InvalidUrl));
    assert_eq!(check("http://").await, Err(SsrfError::InvalidUrl));
    assert_eq!(check(&format!("http://example.com/{}", "a".repeat(2100))).await, Err(SsrfError::InvalidUrl));
}

#[tokio::test]
async fn the_error_message_does_not_reveal_the_address() {
    let error = check("http://metadata.example.com/").await.unwrap_err();

    assert_eq!(error.to_string(), "must point to a public address");
}

#[tokio::test]
async fn localhost_is_rejected_by_the_system_resolver() {
    for url in ["http://localhost/", "http://localhost:3000/", "http://localhost./"] {
        assert!(
            matches!(validate_target(url).await, Err(SsrfError::ForbiddenAddress(_))),
            "{url} should be forbidden"
        );
    }
}

#[tokio::test]
async fn an_unknown_name_reads_the_same_as_a_private_one() {
    let unknown = check("http://nope.example.com/").await.unwrap_err();
    let private = check("http://internal.example.com/").await.unwrap_err();

    assert_ne!(unknown, private);
    assert_eq!(unknown.to_string(), private.to_string());
}
