use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

fn registration<'a>(email: &'a str) -> [(&'static str, &'a str); 4] {
    [
        ("name", "Taylor"),
        ("email", email),
        ("password", "secret-pass-123"),
        ("password_confirmation", "secret-pass-123"),
    ]
}

#[laravel::test]
async fn users_can_register(app: Application) {
    let response = app
        .post("/register")
        .form(registration("Taylor@Example.com"))
        .await;

    response.assert_redirect_to("/");

    app.assert_database_has("users", json!({ "email": "taylor@example.com" }))
        .await;
}

#[laravel::test]
async fn registration_logs_the_user_in(app: Application) {
    let response = app
        .post("/register")
        .form(registration("taylor@example.com"))
        .await;

    response.assert_authenticated();
}

#[laravel::test]
async fn registration_rejects_a_duplicate_email(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/register")
        .form(registration(&user.email))
        .await
        .assert_invalid(&["email"]);

    app.assert_database_count("users", 1).await;

    Ok(())
}

#[laravel::test]
async fn registration_requires_a_confirmed_password(app: Application) {
    app.post("/register")
        .form([
            ("name", "Taylor"),
            ("email", "taylor@example.com"),
            ("password", "secret-pass-123"),
            ("password_confirmation", "different"),
        ])
        .await
        .assert_invalid(&["password"]);

    app.assert_database_empty("users").await;
}

#[laravel::test]
async fn users_can_log_in(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "password" }).await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn login_fails_with_a_wrong_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "wrong")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn login_is_throttled_after_five_failures(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "wrong")])
            .await
            .assert_invalid(&["email"]);
    }

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_too_many_requests()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn users_can_log_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_log_out(app: Application) {
    app.post("/logout").await.assert_unauthorized();
}
