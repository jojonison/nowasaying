use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("matches", |table| {
            table.id();
            table
                .foreign_id("room_id")
                .references("rooms")
                .cascade_on_delete();
            table.string("game").length(32);
            table.string("status").length(16).default("active");
            table.jsonb("state");
            table.big_integer("current_seat_id").nullable();
            table
                .foreign_id("winner_player_id")
                .nullable()
                .references("players")
                .null_on_delete();
            table.timestamp("started_at").use_current();
            table.timestamp("ended_at").nullable();
            table.timestamps();

            table.index(["room_id", "status"]);
        })
        .await
}
