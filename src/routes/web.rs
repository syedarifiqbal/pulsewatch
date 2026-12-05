use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;

use crate::http::handlers::{auth, monitors, workspaces};
use crate::http::middleware::ensure_workspace_member;

pub fn routes(route: &mut Router) {
    route.get("/", async || "PulseWatch");

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.post("/register", auth::register);
        route.post("/login", auth::login);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);

        route.get("/workspaces", workspaces::index);
        route.post("/workspaces", workspaces::store);
    });

    // Everything about one workspace goes in this group, so the member check can't be forgotten.
    route
        .prefix("/workspaces/{workspace}")
        .middleware((Authenticate, ensure_workspace_member))
        .scope_bindings()
        .group(|route| {
            route.get("", workspaces::show);

            route.get("/monitors", monitors::index);
            route.post("/monitors", monitors::store);
            route.get("/monitors/{monitor}", monitors::show);
            route.put("/monitors/{monitor}", monitors::update);
            route.patch("/monitors/{monitor}", monitors::update);
            route.delete("/monitors/{monitor}", monitors::destroy);
        });
}
