use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("monitors", |table| {
            table.id();
            table.foreign_id("workspace_id").constrained().cascade_on_delete();
            table.string("name");
            table.text("url");
            table.string("method").default("GET");
            table.integer("interval_seconds").default(60);
            table.integer("timeout_ms").default(10000);
            table.integer("expected_status").default(200);
            table.boolean("is_active").default(true);
            table.timestamps();

            table.index(["workspace_id", "is_active"]);
        })
        .await
}
