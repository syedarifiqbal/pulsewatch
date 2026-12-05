use app::models::{Heartbeat, Monitor, Role, User, Workspace, WorkspaceMember};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn workspace_with(role: Role) -> laravel::Result<(Workspace, User)> {
    let workspace = Workspace::factory().create().await?;
    let user = User::factory().create().await?;
    create!(WorkspaceMember::factory() { workspace: &workspace, user: &user, role: role }).await?;

    Ok((workspace, user))
}

fn url(workspace: &Workspace, monitor: &Monitor) -> String {
    format!("/workspaces/{}/monitors/{}", workspace.id, monitor.id)
}

// ---- update ----

#[laravel::test]
async fn an_admin_can_change_only_the_fields_they_send(app: Application) -> laravel::Result<()> {
    let (workspace, admin) = workspace_with(Role::Admin).await?;
    let monitor = create!(Monitor::factory() {
        workspace: &workspace,
        name: "Old name",
        url: "https://93.184.216.34/old",
    })
    .await?;

    app.patch(&url(&workspace, &monitor))
        .acting_as(&admin)
        .json(json!({ "name": "New name" }))
        .await
        .assert_ok()
        .assert_json_path("name", "New name")
        .assert_json_path("url", "https://93.184.216.34/old")
        .assert_json_path("interval_seconds", 60);

    app.assert_database_has("monitors", json!({ "id": monitor.id, "name": "New name" })).await;

    Ok(())
}

#[laravel::test]
async fn put_works_like_patch(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;
    let monitor = create!(Monitor::factory() { workspace: &workspace }).await?;

    app.put(&url(&workspace, &monitor))
        .acting_as(&owner)
        .json(json!({ "interval_seconds": 10, "method": "HEAD", "expected_status": 204, "timeout_ms": 2000 }))
        .await
        .assert_ok()
        .assert_json_path("interval_seconds", 10)
        .assert_json_path("method", "HEAD")
        .assert_json_path("expected_status", 204)
        .assert_json_path("timeout_ms", 2000);

    Ok(())
}

#[laravel::test]
async fn a_monitor_can_be_paused_and_resumed(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;
    let monitor = create!(Monitor::factory() { workspace: &workspace }).await?;

    app.patch(&url(&workspace, &monitor))
        .acting_as(&owner)
        .json(json!({ "is_active": false }))
        .await
        .assert_ok()
        .assert_json_path("is_active", false);

    app.patch(&url(&workspace, &monitor))
        .acting_as(&owner)
        .json(json!({ "is_active": true }))
        .await
        .assert_ok()
        .assert_json_path("is_active", true);

    Ok(())
}

#[laravel::test]
async fn a_new_url_is_checked_again(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;
    let monitor = create!(Monitor::factory() { workspace: &workspace, url: "https://93.184.216.34/ok" }).await?;

    for target in ["http://127.0.0.1/", "http://169.254.169.254/", "http://localhost/", "file:///etc/passwd"] {
        app.patch(&url(&workspace, &monitor))
            .acting_as(&owner)
            .json(json!({ "url": target }))
            .await
            .assert_invalid(&["url"]);
    }

    app.assert_database_has(
        "monitors",
        json!({ "id": monitor.id, "url": "https://93.184.216.34/ok" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn invalid_values_are_rejected_and_nothing_changes(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;
    let monitor = create!(Monitor::factory() { workspace: &workspace, name: "Keep me" }).await?;

    for (field, value) in [
        ("name", json!("")),
        ("method", json!("DELETE")),
        ("interval_seconds", json!(45)),
        ("timeout_ms", json!(5)),
        ("expected_status", json!(700)),
    ] {
        app.patch(&url(&workspace, &monitor))
            .acting_as(&owner)
            .json(json!({ field: value }))
            .await
            .assert_invalid(&[field]);
    }

    app.assert_database_has("monitors", json!({ "id": monitor.id, "name": "Keep me", "interval_seconds": 60 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn the_workspace_of_a_monitor_cannot_be_changed(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;
    let other = Workspace::factory().create().await?;
    let monitor = create!(Monitor::factory() { workspace: &workspace }).await?;

    app.patch(&url(&workspace, &monitor))
        .acting_as(&owner)
        .json(json!({ "name": "Moved?", "workspace_id": other.id }))
        .await
        .assert_ok()
        .assert_json_path("workspace_id", workspace.id);

    Ok(())
}

#[laravel::test]
async fn members_cannot_update_and_outsiders_get_a_404(app: Application) -> laravel::Result<()> {
    let (workspace, member) = workspace_with(Role::Member).await?;
    let outsider = User::factory().create().await?;
    let monitor = create!(Monitor::factory() { workspace: &workspace, name: "Untouched" }).await?;
    let target = url(&workspace, &monitor);
    let body = json!({ "name": "Hacked" });

    app.patch(&target).acting_as(&member).json(body.clone()).await.assert_forbidden();
    app.patch(&target).acting_as(&outsider).json(body.clone()).await.assert_not_found();
    app.patch(&target).json(body).await.assert_unauthorized();

    app.assert_database_has("monitors", json!({ "id": monitor.id, "name": "Untouched" })).await;

    Ok(())
}

#[laravel::test]
async fn a_monitor_cannot_be_updated_through_another_workspace(app: Application) -> laravel::Result<()> {
    // Owner of both workspaces: the policy allows each, only the URL scoping tells them apart.
    let (first, user) = workspace_with(Role::Owner).await?;
    let second = Workspace::factory().create().await?;
    create!(WorkspaceMember::factory() { workspace: &second, user: &user, role: Role::Owner }).await?;
    let monitor = create!(Monitor::factory() { workspace: &second, name: "Second's" }).await?;

    app.patch(&url(&first, &monitor))
        .acting_as(&user)
        .json(json!({ "name": "Changed via first" }))
        .await
        .assert_not_found();

    app.assert_database_has("monitors", json!({ "id": monitor.id, "name": "Second's" })).await;

    Ok(())
}

#[laravel::test]
async fn an_update_cannot_make_the_timeout_longer_than_the_interval(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;
    let monitor = create!(Monitor::factory() { workspace: &workspace, interval_seconds: 60, timeout_ms: 30000 }).await?;
    let target = url(&workspace, &monitor);

    // Only the interval is sent, but the stored 30 s timeout no longer fits.
    app.patch(&target)
        .acting_as(&owner)
        .json(json!({ "interval_seconds": 10 }))
        .await
        .assert_invalid(&["interval_seconds"]);

    // Both sent, and the timeout is longer than the new interval.
    app.patch(&target)
        .acting_as(&owner)
        .json(json!({ "interval_seconds": 10, "timeout_ms": 30000 }))
        .await
        .assert_invalid(&["timeout_ms"]);

    // Both sent and consistent.
    app.patch(&target)
        .acting_as(&owner)
        .json(json!({ "interval_seconds": 10, "timeout_ms": 5000 }))
        .await
        .assert_ok()
        .assert_json_path("interval_seconds", 10)
        .assert_json_path("timeout_ms", 5000);

    // Now the stored interval is 10 s: a 20 s timeout alone is too long.
    app.patch(&target)
        .acting_as(&owner)
        .json(json!({ "timeout_ms": 20000 }))
        .await
        .assert_invalid(&["timeout_ms"]);

    app.assert_database_has("monitors", json!({ "id": monitor.id, "interval_seconds": 10, "timeout_ms": 5000 }))
        .await;

    Ok(())
}

// ---- delete ----

#[laravel::test]
async fn an_owner_can_delete_a_monitor_and_its_heartbeats(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;
    let monitor = create!(Monitor::factory() { workspace: &workspace }).await?;
    let keep = create!(Monitor::factory() { workspace: &workspace }).await?;
    create!(Heartbeat { monitor_id: monitor.id, checked_at: laravel::now(), .. }).await?;
    create!(Heartbeat { monitor_id: keep.id, checked_at: laravel::now(), .. }).await?;

    app.delete(&url(&workspace, &monitor))
        .acting_as(&owner)
        .await
        .assert_no_content();

    app.assert_model_missing(&monitor).await;
    app.assert_model_exists(&keep).await;
    app.assert_database_count("heartbeats", 1).await;

    Ok(())
}

#[laravel::test]
async fn an_admin_can_delete_a_monitor(app: Application) -> laravel::Result<()> {
    let (workspace, admin) = workspace_with(Role::Admin).await?;
    let monitor = create!(Monitor::factory() { workspace: &workspace }).await?;

    app.delete(&url(&workspace, &monitor)).acting_as(&admin).await.assert_no_content();

    Ok(())
}

#[laravel::test]
async fn members_cannot_delete_and_outsiders_get_a_404(app: Application) -> laravel::Result<()> {
    let (workspace, member) = workspace_with(Role::Member).await?;
    let outsider = User::factory().create().await?;
    let monitor = create!(Monitor::factory() { workspace: &workspace }).await?;
    let target = url(&workspace, &monitor);

    app.delete(&target).acting_as(&member).await.assert_forbidden();
    app.delete(&target).acting_as(&outsider).await.assert_not_found();
    app.delete(&target).await.assert_unauthorized();

    app.assert_model_exists(&monitor).await;

    Ok(())
}

#[laravel::test]
async fn a_monitor_cannot_be_deleted_through_another_workspace(app: Application) -> laravel::Result<()> {
    let (first, user) = workspace_with(Role::Owner).await?;
    let second = Workspace::factory().create().await?;
    create!(WorkspaceMember::factory() { workspace: &second, user: &user, role: Role::Owner }).await?;
    let monitor = create!(Monitor::factory() { workspace: &second }).await?;

    app.delete(&url(&first, &monitor)).acting_as(&user).await.assert_not_found();

    app.assert_model_exists(&monitor).await;

    Ok(())
}

#[laravel::test]
async fn deleting_frees_a_slot_under_the_limit(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;
    let mut first = None;

    for i in 0..Monitor::MAX_PER_WORKSPACE {
        let monitor = create!(Monitor::factory() { workspace: &workspace, name: format!("Monitor {i}") }).await?;
        first.get_or_insert(monitor);
    }

    let body = json!({ "name": "New one", "url": "https://93.184.216.34/" });
    let list = format!("/workspaces/{}/monitors", workspace.id);

    app.post(&list).acting_as(&owner).json(body.clone()).await.assert_invalid(&["name"]);

    app.delete(&url(&workspace, &first.unwrap())).acting_as(&owner).await.assert_no_content();

    app.post(&list).acting_as(&owner).json(body).await.assert_created();

    Ok(())
}
