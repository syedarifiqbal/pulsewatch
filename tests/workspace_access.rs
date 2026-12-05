use app::models::{Role, User, Workspace, WorkspaceMember};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_owner_can_see_their_workspace(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let workspace = create!(Workspace::factory() { owner: &owner }).await?;
    create!(WorkspaceMember::factory() { workspace: &workspace, user: &owner, role: Role::Owner }).await?;

    app.get(&format!("/workspaces/{}", workspace.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_json_path("id", workspace.id)
        .assert_json_path("slug", workspace.slug.as_str());

    Ok(())
}

#[laravel::test]
async fn any_member_can_see_the_workspace(app: Application) -> laravel::Result<()> {
    let workspace = Workspace::factory().create().await?;
    let member = User::factory().create().await?;
    create!(WorkspaceMember::factory() { workspace: &workspace, user: &member, role: Role::Member }).await?;

    app.get(&format!("/workspaces/{}", workspace.id))
        .acting_as(&member)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn non_members_get_a_404_not_a_403(app: Application) -> laravel::Result<()> {
    let workspace = Workspace::factory().create().await?;
    let outsider = User::factory().create().await?;

    app.get(&format!("/workspaces/{}", workspace.id))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_member_of_another_workspace_cannot_see_this_one(app: Application) -> laravel::Result<()> {
    let mine = Workspace::factory().create().await?;
    let theirs = Workspace::factory().create().await?;
    let user = User::factory().create().await?;
    create!(WorkspaceMember::factory() { workspace: &mine, user: &user, role: Role::Owner }).await?;

    app.get(&format!("/workspaces/{}", mine.id))
        .acting_as(&user)
        .await
        .assert_ok();
    app.get(&format!("/workspaces/{}", theirs.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_missing_workspace_is_a_404_too(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/workspaces/999999")
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_see_a_workspace(app: Application) -> laravel::Result<()> {
    let workspace = Workspace::factory().create().await?;

    app.get(&format!("/workspaces/{}", workspace.id))
        .await
        .assert_unauthorized();

    Ok(())
}
