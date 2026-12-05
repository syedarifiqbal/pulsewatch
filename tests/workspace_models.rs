use app::models::{Role, Workspace, WorkspaceMember};
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_workspace_factory_creates_an_owner(app: Application) -> laravel::Result<()> {
    let workspace = Workspace::factory().create().await?;

    app.assert_model_exists(&workspace).await;
    app.assert_database_count("users", 1).await;
    app.assert_database_has("workspaces", json!({ "owner_id": workspace.owner_id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_member_role_is_stored_as_text(app: Application) -> laravel::Result<()> {
    let member = WorkspaceMember::factory().role(Role::Admin).create().await?;

    assert_eq!(member.role, Role::Admin);
    app.assert_database_has("workspace_members", json!({ "id": member.id, "role": "admin" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_member_defaults_to_the_member_role(_app: Application) -> laravel::Result<()> {
    let member = WorkspaceMember::factory().create().await?;

    assert_eq!(member.role, Role::Member);

    Ok(())
}
