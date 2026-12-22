# Persist live match state in Postgres and broadcast immediately via local Reverb

Active match state is persisted in Postgres transactions and pushed to browsers via `laravel-rust`'s built-in local Reverb server (`reverb:start`) using immediate (non-queued) broadcasts, rather than keeping live matches solely in Rust server memory. Because this platform runs on a local LAN where players connect from phones, tablets, and desktops—and tabs frequently sleep or reload—Postgres-backed state gives seamless reconnection, survives server restarts during development, and feeds completed matches directly into persistent stats without a separate sync layer.

## Considered Options

- **In-memory Rust state with periodic DB snapshots**: Lower per-action latency, but server restarts wipe active matches and add a second state representation alongside Postgres models.
- **Queued Reverb broadcasts (default)**: Adds queue-worker polling latency to every card play and word submission, which feels sluggish in 10-second real-time rounds.

## Consequences

- Running the app on LAN requires starting `reverb:start` alongside the web server and pointing browser Echo clients at the current hostname rather than hardcoded `localhost`.
- Game handlers remain idiomatic stateless Laravel for Rust handlers backed by database transactions.
