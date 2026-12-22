use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("room_messages", |table| {
            table.id();
            table
                .foreign_id("room_id")
                .references("rooms")
                .cascade_on_delete();
            table
                .foreign_id("player_id")
                .references("players")
                .cascade_on_delete();
            table.string("body").length(500);
            table.timestamps();

            table.index(["room_id", "id"]);
        })
        .await
}
