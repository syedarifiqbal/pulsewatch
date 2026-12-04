use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Incident {
    pub id: i64,
    pub monitor_id: i64,
    pub started_at: Timestamp,
    pub resolved_at: Option<Timestamp>,
    pub workflow_id: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
