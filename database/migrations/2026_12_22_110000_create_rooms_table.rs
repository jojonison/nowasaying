use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rooms", |table| {
            table.id();
            table.string("code").length(16).unique();
            table.string("status").length(16).default("open");
            table
                .foreign_id("host_id")
                .references("players")
                .restrict_on_delete();
            table.string("selected_game").length(32).default("wordy");
            table.jsonb("settings");
            table.timestamps();

            table.index(["status", "updated_at"]);
        })
        .await
}
