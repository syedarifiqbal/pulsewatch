use app::models::{Monitor, Role, User, Workspace, WorkspaceMember};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn workspace_with(role: Role) -> laravel::Result<(Workspace, User)> {
    let workspace = Workspace::factory().create().await?;
    let user = User::factory().create().await?;
    create!(WorkspaceMember::factory() { workspace: &workspace, user: &user, role: role }).await?;

    Ok((workspace, user))
}

#[laravel::test]
async fn members_list_the_monitors_of_their_workspace(app: Application) -> laravel::Result<()> {
    let (workspace, member) = workspace_with(Role::Member).await?;
    let other = Workspace::factory().create().await?;

    create!(Monitor::factory() { workspace: &workspace, name: "Zulu API" }).await?;
    create!(Monitor::factory() { workspace: &workspace, name: "Alpha site" }).await?;
    create!(Monitor::factory() { workspace: &other, name: "Not mine" }).await?;

    app.get(&format!("/workspaces/{}/monitors", workspace.id))
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_json_path("total", 2)
        .assert_json_path("data.0.name", "Alpha site")
        .assert_json_path("data.1.name", "Zulu API")
        .assert_json_missing(json!({ "name": "Not mine" }));

    Ok(())
}

#[laravel::test]
async fn the_list_is_paginated(app: Application) -> laravel::Result<()> {
    let (workspace, member) = workspace_with(Role::Member).await?;

    for i in 0..30 {
        create!(Monitor::factory() { workspace: &workspace, name: format!("Monitor {i:02}") }).await?;
    }

    let url = format!("/workspaces/{}/monitors", workspace.id);

    app.get(&url)
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_json_path("total", 30)
        .assert_json_path("per_page", 25)
        .assert_json_path("last_page", 2)
        .assert_json_count_at("data", 25);

    app.get(&format!("{url}?page=2"))
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_json_count_at("data", 5)
        .assert_json_path("data.0.name", "Monitor 25");

    Ok(())
}

#[laravel::test]
async fn an_empty_workspace_has_an_empty_list(app: Application) -> laravel::Result<()> {
    let (workspace, member) = workspace_with(Role::Member).await?;

    app.get(&format!("/workspaces/{}/monitors", workspace.id))
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_json_path("total", 0)
        .assert_json_count_at("data", 0);

    Ok(())
}

#[laravel::test]
async fn outsiders_and_guests_cannot_list_monitors(app: Application) -> laravel::Result<()> {
    let (workspace, _) = workspace_with(Role::Owner).await?;
    let outsider = User::factory().create().await?;
    let url = format!("/workspaces/{}/monitors", workspace.id);

    app.get(&url).acting_as(&outsider).await.assert_not_found();
    app.get(&url).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn members_can_show_a_monitor(app: Application) -> laravel::Result<()> {
    let (workspace, member) = workspace_with(Role::Member).await?;
    let monitor = create!(Monitor::factory() { workspace: &workspace, url: "https://example.com/up" }).await?;

    app.get(&format!("/workspaces/{}/monitors/{}", workspace.id, monitor.id))
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_json_path("id", monitor.id)
        .assert_json_path("url", "https://example.com/up")
        .assert_json_path("interval_seconds", 60);

    Ok(())
}

#[laravel::test]
async fn a_monitor_of_another_workspace_is_a_404_even_for_a_member(app: Application) -> laravel::Result<()> {
    let (mine, member) = workspace_with(Role::Owner).await?;
    let theirs = Workspace::factory().create().await?;
    let foreign = create!(Monitor::factory() { workspace: &theirs }).await?;

    // The user belongs to `mine`, and asks for someone else's monitor through their own workspace URL.
    app.get(&format!("/workspaces/{}/monitors/{}", mine.id, foreign.id))
        .acting_as(&member)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn outsiders_cannot_show_a_monitor(app: Application) -> laravel::Result<()> {
    let (workspace, _) = workspace_with(Role::Owner).await?;
    let monitor = create!(Monitor::factory() { workspace: &workspace }).await?;
    let outsider = User::factory().create().await?;
    let url = format!("/workspaces/{}/monitors/{}", workspace.id, monitor.id);

    app.get(&url).acting_as(&outsider).await.assert_not_found();
    app.get(&url).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_missing_monitor_is_a_404(app: Application) -> laravel::Result<()> {
    let (workspace, member) = workspace_with(Role::Member).await?;

    app.get(&format!("/workspaces/{}/monitors/999999", workspace.id))
        .acting_as(&member)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_monitor_is_only_found_under_its_own_workspace_url(app: Application) -> laravel::Result<()> {
    // The user belongs to both workspaces, so the policy would allow both. Only the URL scoping can tell them apart.
    let (first, user) = workspace_with(Role::Owner).await?;
    let second = Workspace::factory().create().await?;
    create!(WorkspaceMember::factory() { workspace: &second, user: &user, role: Role::Owner }).await?;
    let monitor = create!(Monitor::factory() { workspace: &second }).await?;

    app.get(&format!("/workspaces/{}/monitors/{}", second.id, monitor.id))
        .acting_as(&user)
        .await
        .assert_ok();
    app.get(&format!("/workspaces/{}/monitors/{}", first.id, monitor.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}
