use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("players", |table| {
            table.string("role").default("player");
            table.timestamp("banned_at").nullable();
            table.string("ban_reason").length(255).nullable();

            table.index(["role"]);
            table.index(["banned_at"]);
        })
        .await
}
