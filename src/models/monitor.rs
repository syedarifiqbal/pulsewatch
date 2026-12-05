use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{User, Workspace, WorkspaceMember};

#[model]
pub struct Monitor {
    pub id: i64,
    pub workspace_id: i64,
    pub name: String,
    pub url: String,
    #[default]
    pub method: String,
    #[default]
    pub interval_seconds: i32,
    #[default]
    pub timeout_ms: i32,
    #[default]
    pub expected_status: i32,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
}

impl Monitor {
    /// How many monitors one workspace may have.
    pub const MAX_PER_WORKSPACE: u64 = 50;

    /// The database defaults, for checks that need the value a left-out field will get.
    pub const DEFAULT_INTERVAL_SECONDS: i32 = 60;
    pub const DEFAULT_TIMEOUT_MS: i32 = 10_000;

    /// A check must be able to finish before the next one starts.
    pub const fn timeout_fits_interval(timeout_ms: i32, interval_seconds: i32) -> bool {
        timeout_ms <= interval_seconds * 1000
    }
}

#[factory(Monitor)]
pub struct MonitorFactory;

impl MonitorFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Monitor> {
        create!(Monitor {
            workspace: Workspace::factory(),
            name: fake.company(),
            url: format!("https://{}.example.com/health", fake.unique().slug()),
        })
    }

    pub fn inactive(self) -> Self {
        self.state(|monitor, _| monitor.is_active(false))
    }
}

pub struct MonitorPolicy;

#[policy]
impl MonitorPolicy {
    /// Every member can list the workspace's monitors.
    pub async fn view_any(user: &User, workspace: &Workspace) -> laravel::Result<Access> {
        Self::as_member(user, workspace.id).await
    }

    pub async fn view(user: &User, monitor: &Monitor) -> laravel::Result<Access> {
        Self::as_member(user, monitor.workspace_id).await
    }

    pub async fn create(user: &User, workspace: &Workspace) -> laravel::Result<Access> {
        Self::as_manager(user, workspace.id).await
    }

    pub async fn update(user: &User, monitor: &Monitor) -> laravel::Result<Access> {
        Self::as_manager(user, monitor.workspace_id).await
    }

    pub async fn delete(user: &User, monitor: &Monitor) -> laravel::Result<Access> {
        Self::as_manager(user, monitor.workspace_id).await
    }
}

impl MonitorPolicy {
    /// Non-members get a 404, so outsiders can't tell the monitor or workspace exists.
    async fn as_member(user: &User, workspace_id: i64) -> laravel::Result<Access> {
        let role = WorkspaceMember::role_of(user.id, workspace_id).await?;

        Ok(if role.is_some() { Access::allow() } else { Access::deny_as_not_found() })
    }

    /// Plain members can look but not change: they get a 403 with a reason.
    async fn as_manager(user: &User, workspace_id: i64) -> laravel::Result<Access> {
        Ok(match WorkspaceMember::role_of(user.id, workspace_id).await? {
            None => Access::deny_as_not_found(),
            Some(role) if role.can_manage() => Access::allow(),
            Some(_) => Access::deny("Only workspace owners and admins can manage monitors."),
        })
    }
}
