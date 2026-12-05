use laravel::db::{self, col};
use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::validation::{Sometimes, invalid};

use crate::models::{Monitor, MonitorPolicy, User, Workspace};
use crate::ssrf::SafeUrl;

const PER_PAGE: u64 = 25;

/// The workspace's monitors, a page at a time.
pub async fn index(
    user: Authenticated<User>,
    workspace: Workspace,
) -> laravel::Result<Json<Paginator<Monitor>>> {
    user.authorize(MonitorPolicy::view_any, &workspace).await?;

    let monitors = workspace
        .monitors()
        .order_by(Monitor::name.asc())
        .order_by(Monitor::id.asc())
        .paginate(PER_PAGE)
        .await?;

    Ok(Json(monitors))
}

/// One monitor. The route is scoped, so a monitor of another workspace is a 404.
pub async fn show(user: Authenticated<User>, monitor: Monitor) -> laravel::Result<Json<Monitor>> {
    user.authorize(MonitorPolicy::view, &monitor).await?;

    Ok(Json(monitor))
}

/// Fields left out use the database defaults (GET, every 60 s, 10 s timeout, expects 200, active).
#[laravel::input(fills = Monitor)]
#[validate(authorize(MonitorPolicy::create, route("workspace")))]
pub struct NewMonitor {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(bail, required, max_length(2048), SafeUrl)]
    pub url: String,
    #[validate(one_of("GET", "HEAD"))]
    pub method: Sometimes<String>,
    #[validate(one_of("10", "30", "60"))]
    pub interval_seconds: Sometimes<i32>,
    #[validate(min_value(1000), max_value(30000))]
    pub timeout_ms: Sometimes<i32>,
    #[validate(min_value(100), max_value(599))]
    pub expected_status: Sometimes<i32>,
    pub is_active: Sometimes<bool>,
}

pub async fn store(workspace: Workspace, Valid(input): Valid<NewMonitor>) -> laravel::Result<Created<Monitor>> {
    let monitor = db::transaction(async |_tx| {
        // Lock the workspace row, so two requests can't both pass the count and go over the limit.
        let _locked: Option<i64> = db::table("workspaces")
            .filter(col("id").eq(workspace.id))
            .lock_for_update()
            .value("id")
            .await?;

        if workspace.monitors().count().await? >= Monitor::MAX_PER_WORKSPACE {
            invalid!(name => format!(
                "A workspace can have at most {} monitors.",
                Monitor::MAX_PER_WORKSPACE
            ));
        }

        create!(Monitor { workspace: &workspace, ..input }).await
    })
    .await?;

    Ok(Created(monitor))
}

/// Only the fields the request sends change. A URL that is sent is checked again.
#[laravel::input(fills = Monitor)]
#[validate(authorize(MonitorPolicy::update, route("monitor")))]
pub struct EditMonitor {
    #[validate(required, max_length(255))]
    pub name: Sometimes<String>,
    #[validate(bail, required, max_length(2048), SafeUrl)]
    pub url: Sometimes<String>,
    #[validate(one_of("GET", "HEAD"))]
    pub method: Sometimes<String>,
    #[validate(one_of("10", "30", "60"))]
    pub interval_seconds: Sometimes<i32>,
    #[validate(min_value(1000), max_value(30000))]
    pub timeout_ms: Sometimes<i32>,
    #[validate(min_value(100), max_value(599))]
    pub expected_status: Sometimes<i32>,
    pub is_active: Sometimes<bool>,
}

pub async fn update(mut monitor: Monitor, Valid(input): Valid<EditMonitor>) -> laravel::Result<Json<Monitor>> {
    update!(monitor { ..input }).await?;

    Ok(Json(monitor))
}

pub async fn destroy(user: Authenticated<User>, monitor: Monitor) -> laravel::Result<NoContent> {
    user.authorize(MonitorPolicy::delete, &monitor).await?;

    monitor.delete().await?;

    Ok(NoContent)
}
