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
        .assert_json_count_at("", 2)
        .assert_json_path("0.name", "Apple")
        .assert_json_path("1.name", "Zebra");

    Ok(())
}

#[laravel::test]
async fn users_with_no_workspaces_get_an_empty_list(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/workspaces")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_count_at("", 0);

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
