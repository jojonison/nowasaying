use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("seats", |table| {
            table.id();
            table
                .foreign_id("match_id")
                .references("matches")
                .cascade_on_delete();
            table
                .foreign_id("player_id")
                .references("players")
                .cascade_on_delete();
            table.integer("seat_order");
            table.string("status").length(16).default("active");
            table.integer("placement").nullable();
            table.string("outcome").length(32).nullable();
            table.timestamps();

            table.unique(["match_id", "player_id"]);
            table.unique(["match_id", "seat_order"]);
        })
        .await
}
