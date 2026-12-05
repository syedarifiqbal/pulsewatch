use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;

use crate::http::handlers::auth;

pub fn routes(route: &mut Router) {
    route.get("/", async || "PulseWatch");

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.post("/register", auth::register);
        route.post("/login", auth::login);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);
    });
}
