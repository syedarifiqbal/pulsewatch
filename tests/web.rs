use laravel::testing::prelude::*;

#[laravel::test]
async fn the_home_page_responds(app: Application) {
    app.get("/").await.assert_ok().assert_see("PulseWatch");
}

#[laravel::test]
async fn the_health_check_responds(app: Application) {
    app.get("/up").await.assert_ok();
}
