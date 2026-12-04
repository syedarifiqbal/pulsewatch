use laravel::prelude::*;

pub fn routes(route: &mut Router) {
    route.get("/version", async || env!("CARGO_PKG_VERSION"));
}
