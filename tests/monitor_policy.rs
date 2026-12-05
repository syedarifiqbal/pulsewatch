use app::models::{Monitor, MonitorPolicy, Role, User, Workspace, WorkspaceMember};
use laravel::model::create;
use laravel::testing::prelude::*;

struct Setup {
    workspace: Workspace,
    monitor: Monitor,
    owner: User,
    admin: User,
    member: User,
    outsider: User,
}

async fn setup() -> laravel::Result<Setup> {
    let workspace = Workspace::factory().create().await?;
    let monitor = create!(Monitor::factory() { workspace: &workspace }).await?;

    let mut users = Vec::new();
    for role in [Role::Owner, Role::Admin, Role::Member] {
        let user = User::factory().create().await?;
        create!(WorkspaceMember::factory() { workspace: &workspace, user: &user, role: role }).await?;
        users.push(user);
    }

    let outsider = User::factory().create().await?;
    let mut users = users.into_iter();

    Ok(Setup {
        workspace,
        monitor,
        owner: users.next().unwrap(),
        admin: users.next().unwrap(),
        member: users.next().unwrap(),
        outsider,
    })
}

#[laravel::test]
async fn every_member_can_view_monitors(_app: Application) -> laravel::Result<()> {
    let s = setup().await?;

    for user in [&s.owner, &s.admin, &s.member] {
        assert!(user.can(MonitorPolicy::view_any, &s.workspace).await?);
        assert!(user.can(MonitorPolicy::view, &s.monitor).await?);
    }

    Ok(())
}

#[laravel::test]
async fn owners_and_admins_can_manage_monitors(_app: Application) -> laravel::Result<()> {
    let s = setup().await?;

    for user in [&s.owner, &s.admin] {
        assert!(user.can(MonitorPolicy::create, &s.workspace).await?);
        assert!(user.can(MonitorPolicy::update, &s.monitor).await?);
        assert!(user.can(MonitorPolicy::delete, &s.monitor).await?);
    }

    Ok(())
}

#[laravel::test]
async fn plain_members_cannot_manage_monitors(_app: Application) -> laravel::Result<()> {
    let s = setup().await?;

    assert!(!s.member.can(MonitorPolicy::create, &s.workspace).await?);
    assert!(!s.member.can(MonitorPolicy::update, &s.monitor).await?);
    assert!(!s.member.can(MonitorPolicy::delete, &s.monitor).await?);

    Ok(())
}

#[laravel::test]
async fn outsiders_can_do_nothing(_app: Application) -> laravel::Result<()> {
    let s = setup().await?;
    let user = &s.outsider;

    assert!(!user.can(MonitorPolicy::view_any, &s.workspace).await?);
    assert!(!user.can(MonitorPolicy::view, &s.monitor).await?);
    assert!(!user.can(MonitorPolicy::create, &s.workspace).await?);
    assert!(!user.can(MonitorPolicy::update, &s.monitor).await?);
    assert!(!user.can(MonitorPolicy::delete, &s.monitor).await?);

    Ok(())
}

#[laravel::test]
async fn a_role_in_another_workspace_gives_no_access_here(_app: Application) -> laravel::Result<()> {
    let s = setup().await?;
    let other = Workspace::factory().create().await?;
    let user = User::factory().create().await?;
    create!(WorkspaceMember::factory() { workspace: &other, user: &user, role: Role::Owner }).await?;

    assert!(!user.can(MonitorPolicy::update, &s.monitor).await?);
    assert!(!user.can(MonitorPolicy::create, &s.workspace).await?);

    Ok(())
}

#[laravel::test]
async fn a_denied_member_is_told_why(_app: Application) -> laravel::Result<()> {
    let s = setup().await?;

    let error = s
        .member
        .authorize(MonitorPolicy::update, &s.monitor)
        .await
        .expect_err("members may not update");

    assert!(error.to_string().contains("Only workspace owners and admins"), "{error}");

    Ok(())
}
