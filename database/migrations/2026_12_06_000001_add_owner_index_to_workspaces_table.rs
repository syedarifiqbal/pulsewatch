use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Counts a user's own workspaces (the creation limit) and finds them by owner.
    tx.schema()
        .alter("workspaces", |table| {
            table.index(["owner_id"]);
        })
        .await
}
