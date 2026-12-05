//! Protection against server-side request forgery (SSRF).
//!
//! Monitor URLs come from users, and PulseWatch requests them from inside our network.
//! Without these checks a user could point a monitor at `http://169.254.169.254/` (cloud
//! metadata), `http://localhost:5432/`, or any private service, and read the answer back.

mod ip;
mod rule;
mod target;

pub use ip::is_public_ip;
pub use rule::SafeUrl;
pub use target::{Resolver, SafeTarget, SsrfError, SystemResolver, validate_target, validate_target_with};

pub(crate) use target::resolve_target;
