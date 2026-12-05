use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::str;

use crate::models::{Role, User, Workspace, WorkspaceMember};

const FALLBACK_SLUG: &str = "workspace";
const MAX_SLUG_LENGTH: usize = 40;
const SUFFIX_LENGTH: usize = 6;

/// Creates a workspace owned by `owner`, and adds the owner as its first member.
///
/// Both rows are written in one transaction, so a workspace never exists without its owner.
pub async fn create_workspace(owner: &User, name: &str) -> laravel::Result<Workspace> {
    db::transaction(async |_tx| {
        let slug = unique_slug(name).await?;

        let workspace = create!(Workspace {
            name: name,
            slug: &slug,
            owner: owner,
        })
        .await?;

        create!(WorkspaceMember {
            workspace: &workspace,
            user: owner,
            role: Role::Owner,
        })
        .await?;

        Ok(workspace)
    })
    .await
}

/// Builds a slug from the name. A random suffix is added when the slug is taken.
///
/// The unique index on `workspaces.slug` still guards against two requests
/// picking the same slug at the same moment.
async fn unique_slug(name: &str) -> laravel::Result<String> {
    let mut base: String = name.slug().chars().take(MAX_SLUG_LENGTH).collect();
    base = base.trim_matches('-').to_string();

    if base.is_empty() {
        base = FALLBACK_SLUG.to_string();
    }

    if !slug_exists(&base).await? {
        return Ok(base);
    }

    loop {
        let candidate = format!("{base}-{}", str::random(SUFFIX_LENGTH).to_lowercase());

        if !slug_exists(&candidate).await? {
            return Ok(candidate);
        }
    }
}

async fn slug_exists(slug: &str) -> laravel::Result<bool> {
    Workspace::query().filter(Workspace::slug.eq(slug)).exists().await
}
