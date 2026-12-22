use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("players", |table| {
            table.id();
            table.string("username").unique();
            table.string("password");
            table.remember_token();
            table.timestamps();
        })
        .await
}
