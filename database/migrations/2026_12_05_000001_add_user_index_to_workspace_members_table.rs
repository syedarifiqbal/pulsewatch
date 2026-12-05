use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // The unique index starts with workspace_id, so "workspaces of a user" needs its own index.
    tx.schema()
        .alter("workspace_members", |table| {
            table.index(["user_id"]);
        })
        .await
}
