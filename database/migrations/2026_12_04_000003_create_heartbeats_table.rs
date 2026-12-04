use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("heartbeats", |table| {
            table.id();
            table.foreign_id("monitor_id").constrained().cascade_on_delete();
            table.integer("status_code").nullable();
            table.integer("latency_ms").nullable();
            table.integer("dns_ms").nullable();
            table.integer("tcp_ms").nullable();
            table.integer("tls_ms").nullable();
            table.integer("ttfb_ms").nullable();
            table.text("error_message").nullable();
            table.timestamp("checked_at");

            table.index(["monitor_id", "checked_at"]);
        })
        .await
}
