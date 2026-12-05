use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::str;

use crate::models::{Role, User, Workspace, WorkspaceMember};

const FALLBACK_SLUG: &str = "workspace";
const MAX_NAME_LENGTH: usize = 255;
const MAX_SLUG_LENGTH: usize = 40;
const SUFFIX_LENGTH: usize = 6;
const MAX_SLUG_ATTEMPTS: usize = 5;

/// Creates a workspace owned by `owner`, and adds the owner as its first member.
///
/// Both rows are written in one transaction, so a workspace never exists without its owner.
/// Names longer than the column are cut to fit.
pub async fn create_workspace(owner: &User, name: &str) -> laravel::Result<Workspace> {
    let name: String = name.chars().take(MAX_NAME_LENGTH).collect();

    db::transaction(async |_tx| {
        let workspace = insert_workspace(owner, &name).await?;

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

/// Inserts the workspace with a slug made from its name.
///
/// When the slug is taken, it tries again with a random suffix. Each try runs in its own
/// savepoint, so a unique violation (also from a request racing us) doesn't abort the outer transaction.
async fn insert_workspace(owner: &User, name: &str) -> laravel::Result<Workspace> {
    let base = base_slug(name);

    for attempt in 0..MAX_SLUG_ATTEMPTS {
        let slug = if attempt == 0 {
            base.clone()
        } else {
            format!("{base}-{}", str::random(SUFFIX_LENGTH).to_lowercase())
        };

        let inserted = db::transaction(async |_tx| {
            create!(Workspace {
                name: name,
                slug: &slug,
                owner: owner,
            })
            .await
        })
        .await;

        match inserted {
            Err(error) if db::is_unique_violation(&error) => continue,
            result => return result,
        }
    }

    Err(laravel::Error::msg(format!(
        "could not find a free workspace slug after {MAX_SLUG_ATTEMPTS} tries"
    )))
}

fn base_slug(name: &str) -> String {
    let slug: String = name.slug().chars().take(MAX_SLUG_LENGTH).collect();
    let slug = slug.trim_matches('-');

    if slug.is_empty() { FALLBACK_SLUG.to_string() } else { slug.to_string() }
}
