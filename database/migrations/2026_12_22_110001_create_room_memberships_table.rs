use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("room_memberships", |table| {
            table.id();
            table
                .foreign_id("room_id")
                .references("rooms")
                .cascade_on_delete();
            table
                .foreign_id("player_id")
                .references("players")
                .cascade_on_delete();
            table.string("role").length(16).default("seated");
            table.timestamp("joined_at").use_current();
            table.timestamps();

            table.unique(["room_id", "player_id"]);
            table.index(["room_id", "joined_at", "id"]);
        })
        .await
}
