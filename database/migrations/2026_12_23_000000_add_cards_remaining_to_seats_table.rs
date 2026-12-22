use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("seats", |table| {
            table.integer("cards_remaining").nullable();
        })
        .await
}
