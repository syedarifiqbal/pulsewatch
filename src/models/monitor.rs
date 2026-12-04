use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Monitor {
    pub id: i64,
    pub workspace_id: i64,
    pub name: String,
    pub url: String,
    pub method: String,
    pub interval_seconds: i32,
    pub timeout_ms: i32,
    pub expected_status: i32,
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
