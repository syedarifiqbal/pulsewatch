use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Workspace {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub owner_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
