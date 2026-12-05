use laravel::http::Created;
use laravel::pagination::Paginator;
use laravel::prelude::*;

use crate::actions::create_workspace;
use crate::models::{User, Workspace, WorkspaceMember};

const PER_PAGE: u64 = 25;

#[laravel::input]
#[validate(authenticated)]
pub struct NewWorkspace {
    #[validate(required, max_length(255))]
    name: String,
}

/// The workspaces the logged-in user belongs to.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Paginator<Workspace>>> {
    let memberships = WorkspaceMember::query()
        .filter(WorkspaceMember::user_id.eq(user.id))
        .select_column(WorkspaceMember::workspace_id);

    let workspaces = Workspace::query()
        .filter(Workspace::id.is_in(memberships))
        .order_by(Workspace::name.asc())
        .order_by(Workspace::id.asc())
        .paginate(PER_PAGE)
        .await?;

    Ok(Json(workspaces))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewWorkspace>,
) -> laravel::Result<Created<Workspace>> {
    let workspace = create_workspace(&user, &form.name).await?;

    Ok(Created(workspace))
}

/// The current workspace. The `ensure_workspace_member` middleware already checked access.
pub async fn show(workspace: Workspace) -> Json<Workspace> {
    Json(workspace)
}
