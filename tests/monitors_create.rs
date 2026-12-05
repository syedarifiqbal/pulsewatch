use app::models::{Monitor, Role, User, Workspace, WorkspaceMember};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn workspace_with(role: Role) -> laravel::Result<(Workspace, User)> {
    let workspace = Workspace::factory().create().await?;
    let user = User::factory().create().await?;
    create!(WorkspaceMember::factory() { workspace: &workspace, user: &user, role: role }).await?;

    Ok((workspace, user))
}

fn url(workspace: &Workspace) -> String {
    format!("/workspaces/{}/monitors", workspace.id)
}

#[laravel::test]
async fn an_owner_can_create_a_monitor_with_defaults(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;

    app.post(&url(&workspace))
        .acting_as(&owner)
        .json(json!({ "name": "Marketing site", "url": "https://93.184.216.34/health" }))
        .await
        .assert_created()
        .assert_json_path("name", "Marketing site")
        .assert_json_path("workspace_id", workspace.id)
        .assert_json_path("method", "GET")
        .assert_json_path("interval_seconds", 60)
        .assert_json_path("timeout_ms", 10000)
        .assert_json_path("expected_status", 200)
        .assert_json_path("is_active", true);

    app.assert_database_count("monitors", 1).await;

    Ok(())
}

#[laravel::test]
async fn an_admin_can_set_every_option(app: Application) -> laravel::Result<()> {
    let (workspace, admin) = workspace_with(Role::Admin).await?;

    app.post(&url(&workspace))
        .acting_as(&admin)
        .json(json!({
            "name": "Billing API",
            "url": "https://93.184.216.34:8443/ping",
            "method": "HEAD",
            "interval_seconds": 10,
            "timeout_ms": 3000,
            "expected_status": 204,
            "is_active": false,
        }))
        .await
        .assert_created()
        .assert_json_path("method", "HEAD")
        .assert_json_path("interval_seconds", 10)
        .assert_json_path("timeout_ms", 3000)
        .assert_json_path("expected_status", 204)
        .assert_json_path("is_active", false);

    Ok(())
}

#[laravel::test]
async fn a_plain_member_cannot_create_a_monitor(app: Application) -> laravel::Result<()> {
    let (workspace, member) = workspace_with(Role::Member).await?;

    app.post(&url(&workspace))
        .acting_as(&member)
        .json(json!({ "name": "Nope", "url": "https://93.184.216.34/" }))
        .await
        .assert_forbidden();

    app.assert_database_empty("monitors").await;

    Ok(())
}

#[laravel::test]
async fn authorization_is_checked_before_validation(app: Application) -> laravel::Result<()> {
    let (workspace, member) = workspace_with(Role::Member).await?;

    // A member sending garbage learns nothing about the rules: they are told "forbidden".
    app.post(&url(&workspace))
        .acting_as(&member)
        .json(json!({ "name": "", "url": "nonsense" }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn outsiders_get_a_404_and_guests_a_401(app: Application) -> laravel::Result<()> {
    let (workspace, _) = workspace_with(Role::Owner).await?;
    let outsider = User::factory().create().await?;
    let body = json!({ "name": "Nope", "url": "https://93.184.216.34/" });

    app.post(&url(&workspace)).acting_as(&outsider).json(body.clone()).await.assert_not_found();
    app.post(&url(&workspace)).json(body).await.assert_unauthorized();

    app.assert_database_empty("monitors").await;

    Ok(())
}

#[laravel::test]
async fn the_name_and_url_are_required(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;

    app.post(&url(&workspace))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_invalid(&["name", "url"]);

    Ok(())
}

#[laravel::test]
async fn private_and_unsafe_urls_are_rejected(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;

    for target in [
        "http://127.0.0.1/",
        "http://localhost:5432/",
        "http://169.254.169.254/latest/meta-data/",
        "http://10.0.0.5/admin",
        "http://[::1]/",
        "http://2130706433/",
        "file:///etc/passwd",
        "http://user:pw@93.184.216.34/",
    ] {
        app.post(&url(&workspace))
            .acting_as(&owner)
            .json(json!({ "name": "Evil", "url": target }))
            .await
            .assert_invalid(&["url"]);
    }

    app.assert_database_empty("monitors").await;

    Ok(())
}

#[laravel::test]
async fn options_outside_the_allowed_values_are_rejected(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;

    for (field, value) in [
        ("method", json!("DELETE")),
        ("method", json!("get")),
        ("interval_seconds", json!(5)),
        ("interval_seconds", json!(45)),
        ("interval_seconds", json!(3600)),
        ("timeout_ms", json!(10)),
        ("timeout_ms", json!(120000)),
        ("expected_status", json!(99)),
        ("expected_status", json!(600)),
    ] {
        let mut body = json!({ "name": "Site", "url": "https://93.184.216.34/" });
        body[field] = value.clone();

        app.post(&url(&workspace))
            .acting_as(&owner)
            .json(body)
            .await
            .assert_invalid(&[field]);
    }

    app.assert_database_empty("monitors").await;

    Ok(())
}

#[laravel::test]
async fn each_allowed_interval_is_accepted(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;

    for interval in [10, 30, 60] {
        app.post(&url(&workspace))
            .acting_as(&owner)
            .json(json!({ "name": "Site", "url": "https://93.184.216.34/", "interval_seconds": interval }))
            .await
            .assert_created()
            .assert_json_path("interval_seconds", interval);
    }

    Ok(())
}

#[laravel::test]
async fn a_workspace_cannot_have_more_than_the_limit(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;

    for i in 0..Monitor::MAX_PER_WORKSPACE {
        create!(Monitor::factory() { workspace: &workspace, name: format!("Monitor {i}") }).await?;
    }

    app.post(&url(&workspace))
        .acting_as(&owner)
        .json(json!({ "name": "One too many", "url": "https://93.184.216.34/" }))
        .await
        .assert_invalid(&["name"])
        .assert_invalid_messages(&[("name", "at most 50 monitors")]);

    app.assert_database_count("monitors", Monitor::MAX_PER_WORKSPACE).await;

    Ok(())
}

#[laravel::test]
async fn the_limit_is_per_workspace(app: Application) -> laravel::Result<()> {
    let (full, _) = workspace_with(Role::Owner).await?;
    let (empty, owner) = workspace_with(Role::Owner).await?;

    for i in 0..Monitor::MAX_PER_WORKSPACE {
        create!(Monitor::factory() { workspace: &full, name: format!("Monitor {i}") }).await?;
    }

    app.post(&url(&empty))
        .acting_as(&owner)
        .json(json!({ "name": "Fine", "url": "https://93.184.216.34/" }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn the_monitor_always_lands_in_the_workspace_of_the_url(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;
    let other = Workspace::factory().create().await?;

    // A client cannot choose the workspace by sending workspace_id in the body.
    app.post(&url(&workspace))
        .acting_as(&owner)
        .json(json!({ "name": "Site", "url": "https://93.184.216.34/", "workspace_id": other.id }))
        .await
        .assert_created()
        .assert_json_path("workspace_id", workspace.id);

    Ok(())
}

#[laravel::test]
async fn the_timeout_cannot_be_longer_than_the_interval(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;
    let target = url(&workspace);

    // 10 s interval with a 30 s timeout: checks would pile up.
    app.post(&target)
        .acting_as(&owner)
        .json(json!({ "name": "Site", "url": "https://93.184.216.34/", "interval_seconds": 10, "timeout_ms": 30000 }))
        .await
        .assert_invalid(&["timeout_ms"]);

    // A longer interval makes the same timeout fine, and equal is fine.
    app.post(&target)
        .acting_as(&owner)
        .json(json!({ "name": "Site", "url": "https://93.184.216.34/", "interval_seconds": 30, "timeout_ms": 30000 }))
        .await
        .assert_created();

    // The default timeout (10 s) fits the shortest interval (10 s).
    app.post(&target)
        .acting_as(&owner)
        .json(json!({ "name": "Site", "url": "https://93.184.216.34/", "interval_seconds": 10 }))
        .await
        .assert_created();

    // A long timeout with the default interval (60 s) is fine.
    app.post(&target)
        .acting_as(&owner)
        .json(json!({ "name": "Site", "url": "https://93.184.216.34/", "timeout_ms": 25000 }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn whitespace_around_the_name_and_url_is_removed_before_saving(app: Application) -> laravel::Result<()> {
    let (workspace, owner) = workspace_with(Role::Owner).await?;

    app.post(&url(&workspace))
        .acting_as(&owner)
        .json(json!({ "name": "  Padded  ", "url": "  https://93.184.216.34/health  " }))
        .await
        .assert_created()
        .assert_json_path("name", "Padded")
        .assert_json_path("url", "https://93.184.216.34/health");

    Ok(())
}
