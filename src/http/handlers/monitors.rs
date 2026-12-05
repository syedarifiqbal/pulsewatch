use laravel::pagination::Paginator;
use laravel::prelude::*;

use crate::models::{Monitor, MonitorPolicy, User, Workspace};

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
