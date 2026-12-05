use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{User, Workspace};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Admin,
    Member,
}

#[model]
pub struct WorkspaceMember {
    pub id: i64,
    pub workspace_id: i64,
    pub user_id: i64,
    pub role: Role,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[factory(WorkspaceMember)]
pub struct WorkspaceMemberFactory;

impl WorkspaceMemberFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<WorkspaceMember> {
        create!(WorkspaceMember {
            workspace: Workspace::factory(),
            user: User::factory(),
            role: Role::Member,
        })
    }

    pub fn role(self, role: Role) -> Self {
        self.state(move |member, _| member.role(role))
    }
}
