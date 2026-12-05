use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Workspace;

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
