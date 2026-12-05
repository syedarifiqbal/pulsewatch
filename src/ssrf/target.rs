use std::fmt;
use std::future::Future;
use std::io;
use std::net::IpAddr;
use std::time::Duration;

use tokio::net::lookup_host;
use url::{Host, Url};

use super::is_public_ip;

const MAX_URL_LENGTH: usize = 2048;
const DNS_TIMEOUT: Duration = Duration::from_secs(5);

/// A URL that passed the SSRF checks, with the addresses it resolved to.
///
/// Connect to `addrs` and not to `host`. Looking the name up a second time would let a
/// hostile DNS server answer with a public address now and a private one later
/// ("DNS rebinding"). The checker pins the connection to these addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeTarget {
    pub url: Url,
    pub host: String,
    pub port: u16,
    pub addrs: Vec<IpAddr>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SsrfError {
    InvalidUrl,
    UnsupportedScheme,
    CredentialsNotAllowed,
    MissingHost,
    UnresolvableHost,
    /// The host is, or resolves to, a private or reserved address.
    ForbiddenAddress(IpAddr),
}

impl fmt::Display for SsrfError {
    /// Safe to show to a user. It never says which address the name resolved to, and an
    /// unknown name reads the same as a private one, so nobody can map our internal DNS.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidUrl => "must be a valid URL",
            Self::UnsupportedScheme => "must start with http:// or https://",
            Self::CredentialsNotAllowed => "must not contain a username or password",
            Self::MissingHost => "must include a host name",
            Self::UnresolvableHost | Self::ForbiddenAddress(_) => "must point to a public address",
        })
    }
}

impl std::error::Error for SsrfError {}

/// Looks up the addresses of a host name.
pub trait Resolver {
    fn resolve(&self, host: &str, port: u16) -> impl Future<Output = io::Result<Vec<IpAddr>>> + Send;
}

/// Resolves names with the operating system, like any HTTP client would.
pub struct SystemResolver;

impl Resolver for SystemResolver {
    async fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<IpAddr>> {
        let lookup = tokio::time::timeout(DNS_TIMEOUT, lookup_host((host, port)))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "dns lookup timed out"))??;

        Ok(lookup.map(|address| address.ip()).collect())
    }
}

/// Checks that `raw` is an http(s) URL whose host is a public address.
pub async fn validate_target(raw: &str) -> Result<SafeTarget, SsrfError> {
    validate_target_with(raw, &SystemResolver).await
}

/// Same as [`validate_target`], with your own resolver (tests use a fake one).
///
/// Every address the name resolves to must be public. One private answer among public
/// ones is enough to reject, because the HTTP client might pick that one.
pub async fn validate_target_with(raw: &str, resolver: &impl Resolver) -> Result<SafeTarget, SsrfError> {
    let target = resolve_target(raw, resolver).await?;

    if let Some(ip) = target.addrs.iter().copied().find(|ip| !is_public_ip(*ip)) {
        return Err(SsrfError::ForbiddenAddress(ip));
    }

    Ok(target)
}

/// Parses and resolves a URL like [`validate_target_with`], but does NOT check that the
/// addresses are public. Only the checker's `AnyAddress` test policy may call this directly.
pub(crate) async fn resolve_target(raw: &str, resolver: &impl Resolver) -> Result<SafeTarget, SsrfError> {
    if raw.len() > MAX_URL_LENGTH {
        return Err(SsrfError::InvalidUrl);
    }

    let url = Url::parse(raw.trim()).map_err(|_| SsrfError::InvalidUrl)?;

    if !matches!(url.scheme(), "http" | "https") {
        return Err(SsrfError::UnsupportedScheme);
    }

    if !url.username().is_empty() || url.password().is_some() {
        return Err(SsrfError::CredentialsNotAllowed);
    }

    let port = url.port_or_known_default().ok_or(SsrfError::InvalidUrl)?;

    // The `url` crate has already turned forms like `2130706433`, `0x7f.1` and `127.1` into 127.0.0.1.
    let (host, addrs) = match url.host().ok_or(SsrfError::MissingHost)? {
        Host::Ipv4(ip) => (ip.to_string(), vec![IpAddr::V4(ip)]),
        Host::Ipv6(ip) => (ip.to_string(), vec![IpAddr::V6(ip)]),
        Host::Domain(domain) => {
            let addrs = resolver
                .resolve(domain, port)
                .await
                .map_err(|_| SsrfError::UnresolvableHost)?;

            (domain.to_string(), addrs)
        }
    };

    if addrs.is_empty() {
        return Err(SsrfError::UnresolvableHost);
    }

    Ok(SafeTarget { url, host, port, addrs })
}
