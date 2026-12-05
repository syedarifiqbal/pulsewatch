use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::models::{User, Workspace, WorkspacePolicy};

/// Guards every route under `/workspaces/{workspace}`.
///
/// The logged-in user must belong to the workspace the URL names. Handlers behind
/// this middleware can take `workspace: Workspace` and trust the user may see it.
#[middleware]
pub async fn ensure_workspace_member(
    user: Authenticated<User>,
    workspace: Workspace,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    user.authorize(WorkspacePolicy::view, &workspace).await?;

    Ok(next.run(request).await)
}
