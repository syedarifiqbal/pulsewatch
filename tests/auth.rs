use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

fn registration(email: &str) -> [(&'static str, &str); 4] {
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
async fn registration_creates_a_workspace_owned_by_the_user(app: Application) -> laravel::Result<()> {
    app.post("/register")
        .form(registration("taylor@example.com"))
        .await
        .assert_redirect_to("/");

    let user = User::first_where(User::email.eq("taylor@example.com"))
        .await?
        .expect("registered user");

    app.assert_database_count("workspaces", 1).await;
    app.assert_database_has(
        "workspaces",
        json!({ "owner_id": user.id, "name": "Taylor's workspace" }),
    )
    .await;
    app.assert_database_has(
        "workspace_members",
        json!({ "user_id": user.id, "role": "owner" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_failed_registration_creates_no_workspace(app: Application) {
    app.post("/register")
        .form([
            ("name", "Taylor"),
            ("email", "taylor@example.com"),
            ("password", "secret-pass-123"),
            ("password_confirmation", "different"),
        ])
        .await
        .assert_invalid(&["password"]);

    app.assert_database_empty("workspaces").await;
    app.assert_database_empty("workspace_members").await;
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
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;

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
    let user = create!(User::factory() { password: "password" }).await?;

    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;

    login.assert_authenticated_as(&user);

    app.post("/logout")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_log_out(app: Application) {
    app.post("/logout").await.assert_unauthorized();
}

#[laravel::test]
async fn a_successful_login_clears_the_failed_attempts(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "password" }).await?;

    for _ in 0..4 {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "wrong")])
            .await
            .assert_invalid(&["email"]);
    }

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_authenticated_as(&user);

    for _ in 0..4 {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "wrong")])
            .await
            .assert_invalid(&["email"]);
    }

    Ok(())
}

#[laravel::test]
async fn login_is_throttled_per_ip_across_emails(app: Application) {
    for i in 0..20 {
        let email = format!("nobody{i}@example.com");

        app.post("/login")
            .form([("email", email.as_str()), ("password", "wrong")])
            .await
            .assert_invalid(&["email"]);
    }

    app.post("/login")
        .form([("email", "another@example.com"), ("password", "wrong")])
        .await
        .assert_too_many_requests();
}

#[laravel::test]
async fn successful_logins_do_not_count_against_the_ip_limit(app: Application) -> laravel::Result<()> {
    for i in 0..25 {
        let user = create!(User::factory() { email: format!("user{i}@example.com"), password: "password" }).await?;

        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "password")])
            .await
            .assert_authenticated_as(&user);
    }

    Ok(())
}

#[laravel::test]
async fn registration_accepts_a_very_long_name(app: Application) {
    let name = "x".repeat(255);

    app.post("/register")
        .form([
            ("name", name.as_str()),
            ("email", "long@example.com"),
            ("password", "secret-pass-123"),
            ("password_confirmation", "secret-pass-123"),
        ])
        .await
        .assert_redirect_to("/")
        .assert_authenticated();

    app.assert_database_count("workspaces", 1).await;
    app.assert_database_has(
        "workspaces",
        json!({ "name": format!("{}'s workspace", "x".repeat(200)) }),
    )
    .await;
}

#[laravel::test]
async fn login_fails_for_an_unknown_email(app: Application) {
    app.post("/login")
        .form([("email", "nobody@example.com"), ("password", "password")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();
}

#[laravel::test]
async fn registration_requires_a_name_and_a_valid_email(app: Application) {
    app.post("/register")
        .form([
            ("email", "not-an-email"),
            ("password", "secret-pass-123"),
            ("password_confirmation", "secret-pass-123"),
        ])
        .await
        .assert_invalid(&["name", "email"]);

    app.assert_database_empty("users").await;
}

#[laravel::test]
async fn logged_in_users_are_redirected_away_from_guest_routes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .acting_as(&user)
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect();

    app.post("/register")
        .acting_as(&user)
        .form(registration("other@example.com"))
        .await
        .assert_redirect();

    app.assert_database_count("users", 1).await;

    Ok(())
}

#[laravel::test]
async fn the_email_throttle_ignores_letter_case(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "bob@example.com", password: "password" }).await?;

    for email in ["bob@example.com", "Bob@example.com", "BOB@example.com", "bOb@example.com", "boB@example.com"] {
        app.post("/login")
            .form([("email", email), ("password", "wrong")])
            .await
            .assert_invalid(&["email"]);
    }

    app.post("/login")
        .form([("email", "BOB@EXAMPLE.COM"), ("password", "password")])
        .await
        .assert_too_many_requests();

    assert_eq!(user.email, "bob@example.com");

    Ok(())
}
