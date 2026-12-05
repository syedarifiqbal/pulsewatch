use app::models::{Monitor, Workspace};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_new_monitor_gets_the_database_defaults(_app: Application) -> laravel::Result<()> {
    let monitor = Monitor::factory().create().await?;

    assert_eq!(monitor.method, "GET");
    assert_eq!(monitor.interval_seconds, 60);
    assert_eq!(monitor.timeout_ms, 10_000);
    assert_eq!(monitor.expected_status, 200);
    assert!(monitor.is_active);

    Ok(())
}

#[laravel::test]
async fn the_inactive_state_pauses_a_monitor(_app: Application) -> laravel::Result<()> {
    let monitor = Monitor::factory().inactive().create().await?;

    assert!(!monitor.is_active);

    Ok(())
}

#[laravel::test]
async fn a_workspace_lists_only_its_own_monitors(_app: Application) -> laravel::Result<()> {
    let mine = Workspace::factory().create().await?;
    let theirs = Workspace::factory().create().await?;

    create!(Monitor::factory() { workspace: &mine }).await?;
    create!(Monitor::factory() { workspace: &mine }).await?;
    create!(Monitor::factory() { workspace: &theirs }).await?;

    assert_eq!(mine.monitors().count().await?, 2);
    assert_eq!(theirs.monitors().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn deleting_a_workspace_deletes_its_monitors(app: Application) -> laravel::Result<()> {
    let workspace = Workspace::factory().create().await?;
    create!(Monitor::factory() { workspace: &workspace }).await?;

    workspace.delete().await?;

    app.assert_database_empty("monitors").await;

    Ok(())
}
