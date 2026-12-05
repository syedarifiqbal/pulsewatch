use app::models::{Role, User, Workspace, WorkspaceMember};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_cannot_list_workspaces(app: Application) {
    app.get("/workspaces").await.assert_unauthorized();
}

#[laravel::test]
async fn guests_cannot_create_workspaces(app: Application) {
    app.post("/workspaces")
        .json(json!({ "name": "Acme" }))
        .await
        .assert_unauthorized();

    app.assert_database_empty("workspaces").await;
}

#[laravel::test]
async fn users_see_only_their_workspaces_sorted_by_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;

    let zebra = create!(Workspace::factory() { owner: &user, name: "Zebra" }).await?;
    let apple = create!(Workspace::factory() { owner: &other, name: "Apple" }).await?;
    let hidden = create!(Workspace::factory() { owner: &other, name: "Hidden" }).await?;

    create!(WorkspaceMember::factory() { workspace: &zebra, user: &user, role: Role::Owner }).await?;
    create!(WorkspaceMember::factory() { workspace: &apple, user: &user, role: Role::Member }).await?;
    create!(WorkspaceMember::factory() { workspace: &hidden, user: &other, role: Role::Owner }).await?;

    app.get("/workspaces")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("total", 2)
        .assert_json_path("data.0.name", "Apple")
        .assert_json_path("data.1.name", "Zebra");

    Ok(())
}

#[laravel::test]
async fn users_with_no_workspaces_get_an_empty_list(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/workspaces")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("total", 0)
        .assert_json_count_at("data", 0);

    Ok(())
}

#[laravel::test]
async fn users_can_create_a_workspace(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/workspaces")
        .acting_as(&user)
        .json(json!({ "name": "Acme Inc" }))
        .await
        .assert_created()
        .assert_json_path("name", "Acme Inc")
        .assert_json_path("slug", "acme-inc")
        .assert_json_path("owner_id", user.id);

    app.assert_database_has("workspaces", json!({ "slug": "acme-inc", "owner_id": user.id }))
        .await;
    app.assert_database_has("workspace_members", json!({ "user_id": user.id, "role": "owner" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_workspace_needs_a_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/workspaces")
        .acting_as(&user)
        .json(json!({ "name": "" }))
        .await
        .assert_invalid(&["name"]);

    app.assert_database_empty("workspaces").await;

    Ok(())
}

#[laravel::test]
async fn the_workspace_list_is_paginated(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for i in 0..30 {
        let workspace = create!(Workspace::factory() { name: format!("Space {i:02}") }).await?;
        create!(WorkspaceMember::factory() { workspace: &workspace, user: &user, role: Role::Member }).await?;
    }

    app.get("/workspaces")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("total", 30)
        .assert_json_count_at("data", 25);

    app.get("/workspaces?page=2")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_count_at("data", 5);

    Ok(())
}

#[laravel::test]
async fn a_user_can_own_only_a_limited_number_of_workspaces(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for i in 0..Workspace::MAX_OWNED_PER_USER {
        app.post("/workspaces")
            .acting_as(&user)
            .json(json!({ "name": format!("Space {i}") }))
            .await
            .assert_created();
    }

    app.post("/workspaces")
        .acting_as(&user)
        .json(json!({ "name": "One too many" }))
        .await
        .assert_invalid(&["name"])
        .assert_invalid_messages(&[("name", "at most 5 workspaces")]);

    app.assert_database_count("workspaces", Workspace::MAX_OWNED_PER_USER).await;
    app.assert_database_count("workspace_members", Workspace::MAX_OWNED_PER_USER).await;

    Ok(())
}

#[laravel::test]
async fn workspaces_you_only_belong_to_do_not_count_toward_the_limit(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for _ in 0..Workspace::MAX_OWNED_PER_USER + 2 {
        let workspace = Workspace::factory().create().await?;
        create!(WorkspaceMember::factory() { workspace: &workspace, user: &user, role: Role::Member }).await?;
    }

    app.post("/workspaces")
        .acting_as(&user)
        .json(json!({ "name": "Mine" }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn the_limit_is_per_user(app: Application) -> laravel::Result<()> {
    let busy = User::factory().create().await?;
    let other = User::factory().create().await?;

    for i in 0..Workspace::MAX_OWNED_PER_USER {
        app.post("/workspaces").acting_as(&busy).json(json!({ "name": format!("Busy {i}") })).await.assert_created();
    }

    app.post("/workspaces").acting_as(&other).json(json!({ "name": "Fresh" })).await.assert_created();

    Ok(())
}

#[laravel::test]
async fn registering_is_never_blocked_by_the_limit(app: Application) {
    app.post("/register")
        .form([
            ("name", "Taylor"),
            ("email", "taylor@example.com"),
            ("password", "secret-pass-123"),
            ("password_confirmation", "secret-pass-123"),
        ])
        .await
        .assert_redirect_to("/");

    app.assert_database_count("workspaces", 1).await;
}
