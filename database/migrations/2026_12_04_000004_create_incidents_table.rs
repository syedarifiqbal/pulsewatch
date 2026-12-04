use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("incidents", |table| {
            table.id();
            table.foreign_id("monitor_id").constrained().cascade_on_delete();
            table.timestamp("started_at");
            table.timestamp("resolved_at").nullable();
            table.string("workflow_id").nullable();
            table.timestamps();

            table.index(["monitor_id", "resolved_at"]);
        })
        .await
}
