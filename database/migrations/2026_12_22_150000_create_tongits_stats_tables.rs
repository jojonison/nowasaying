use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tongits_hand_results", |table| {
            table.id();
            table
                .foreign_id("match_id")
                .references("matches")
                .cascade_on_delete();
            table
                .foreign_id("player_id")
                .references("players")
                .cascade_on_delete();
            table.integer("hand_number");
            table.boolean("is_winner").default(false);
            table.string("win_method").length(32).nullable();
            table.boolean("is_burned").default(false);
            table.integer("deadwood");
            table.integer("turn_count");
            table.timestamps();

            table.index(["match_id", "hand_number"]);
            table.index("player_id");
            table.index(["is_winner", "win_method"]);
        })
        .await?;

    tx.schema()
        .create("tongits_melds", |table| {
            table.id();
            table
                .foreign_id("match_id")
                .references("matches")
                .cascade_on_delete();
            table
                .foreign_id("player_id")
                .references("players")
                .cascade_on_delete();
            table.integer("hand_number");
            table.string("kind").length(16);
            table.integer("size");
            table.jsonb("cards");
            table.timestamps();

            table.index(["match_id", "hand_number"]);
            table.index("player_id");
        })
        .await?;

    tx.query("CREATE INDEX tongits_melds_kind_size_desc_idx ON tongits_melds (kind, size DESC)")
        .statement()
        .await?;

    Ok(())
}
