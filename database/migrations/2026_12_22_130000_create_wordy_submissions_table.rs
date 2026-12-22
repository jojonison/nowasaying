use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("wordy_submissions", |table| {
            table.id();
            table
                .foreign_id("match_id")
                .references("matches")
                .cascade_on_delete();
            table
                .foreign_id("player_id")
                .references("players")
                .cascade_on_delete();
            table.integer("round_number");
            table.string("word").length(64);
            table.integer("length");
            table.boolean("is_valid").default(false);
            table.boolean("is_winner").default(false);
            table.timestamps();

            table.index(["match_id", "round_number"]);
            table.index(["player_id"]);
        })
        .await?;

    tx.query(
        "CREATE INDEX wordy_submissions_valid_length_desc_idx ON wordy_submissions (is_valid, length DESC)",
    )
    .statement()
    .await?;

    Ok(())
}
