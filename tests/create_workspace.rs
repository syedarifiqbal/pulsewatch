use app::actions::create_workspace;
use app::models::{Role, User, WorkspaceMember};
use laravel::testing::prelude::*;

#[laravel::test]
async fn it_creates_a_workspace_owned_by_the_user(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    let workspace = create_workspace(&owner, "Acme Inc").await?;

    assert_eq!(workspace.name, "Acme Inc");
    assert_eq!(workspace.slug, "acme-inc");
    assert_eq!(workspace.owner_id, owner.id);
    app.assert_database_has(
        "workspaces",
        json!({ "id": workspace.id, "owner_id": owner.id, "slug": "acme-inc" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn it_adds_the_owner_as_the_first_member(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    let workspace = create_workspace(&owner, "Acme Inc").await?;

    app.assert_database_count("workspace_members", 1).await;
    app.assert_database_has(
        "workspace_members",
        json!({ "workspace_id": workspace.id, "user_id": owner.id, "role": "owner" }),
    )
    .await;

    let member = WorkspaceMember::first_where(WorkspaceMember::user_id.eq(owner.id))
        .await?
        .expect("owner membership");
    assert_eq!(member.role, Role::Owner);

    Ok(())
}

#[laravel::test]
async fn it_gives_a_taken_slug_a_random_suffix(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    let first = create_workspace(&owner, "Acme Inc").await?;
    let second = create_workspace(&owner, "Acme Inc").await?;

    assert_eq!(first.slug, "acme-inc");
    assert_ne!(second.slug, first.slug);
    assert!(second.slug.starts_with("acme-inc-"), "got {}", second.slug);
    app.assert_database_count("workspaces", 2).await;

    Ok(())
}

#[laravel::test]
async fn it_falls_back_when_the_name_has_no_slug_characters(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    let workspace = create_workspace(&owner, "!!!").await?;

    assert_eq!(workspace.slug, "workspace");

    Ok(())
}

#[laravel::test]
async fn it_keeps_long_slugs_short(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let name = "a".repeat(200);

    let workspace = create_workspace(&owner, &name).await?;

    assert_eq!(workspace.slug.len(), 40);

    Ok(())
}

#[laravel::test]
async fn it_cuts_a_name_that_is_longer_than_the_column(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let name = "n".repeat(300);

    let workspace = create_workspace(&owner, &name).await?;

    assert_eq!(workspace.name.chars().count(), 255);
    app.assert_database_count("workspaces", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_taken_slug_does_not_break_the_surrounding_transaction(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    create_workspace(&owner, "Acme Inc").await?;

    // The second call hits the unique index, retries, and must still write its membership.
    let second = create_workspace(&owner, "Acme Inc").await?;

    app.assert_database_has(
        "workspace_members",
        json!({ "workspace_id": second.id, "user_id": owner.id, "role": "owner" }),
    )
    .await;

    Ok(())
}
