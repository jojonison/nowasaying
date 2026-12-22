use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("pusoy_dos_hands", |table| {
            table.id();
            table
                .foreign_id("match_id")
                .references("matches")
                .cascade_on_delete();
            table
                .foreign_id("player_id")
                .references("players")
                .cascade_on_delete();
            table.string("category").length(32);
            table.big_integer("rank_score");
            table.jsonb("cards");
            table.timestamps();

            table.index("match_id");
            table.index("player_id");
        })
        .await?;

    tx.query("CREATE INDEX pusoy_dos_hands_rank_score_desc_index ON pusoy_dos_hands (rank_score DESC)")
        .statement()
        .await?;

    Ok(())
}
