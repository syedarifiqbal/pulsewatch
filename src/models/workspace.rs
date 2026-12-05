use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Monitor, User, WorkspaceMember};

#[model]
pub struct Workspace {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub owner_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub owner: BelongsTo<User>,
    #[has_many]
    pub members: HasMany<WorkspaceMember>,
    #[has_many]
    pub monitors: HasMany<Monitor>,
}

#[factory(Workspace)]
pub struct WorkspaceFactory;

impl WorkspaceFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Workspace> {
        create!(Workspace {
            owner: User::factory(),
            name: fake.company(),
            slug: fake.unique().slug(),
        })
    }
}

pub struct WorkspacePolicy;

#[policy]
impl WorkspacePolicy {
    /// Only members may see a workspace. Everyone else gets a 404, so outsiders can't tell it exists.
    pub async fn view(user: &User, workspace: &Workspace) -> laravel::Result<Access> {
        let is_member = WorkspaceMember::query()
            .filter(WorkspaceMember::workspace_id.eq(workspace.id) & WorkspaceMember::user_id.eq(user.id))
            .exists()
            .await?;

        Ok(if is_member { Access::allow() } else { Access::deny_as_not_found() })
    }
}
