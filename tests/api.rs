use laravel::testing::prelude::*;

#[laravel::test]
async fn the_version_route_responds(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_see(env!("CARGO_PKG_VERSION"));
}
