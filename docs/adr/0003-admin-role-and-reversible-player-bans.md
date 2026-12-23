# Store Admin role on Player and use reversible Bans instead of deletion

Platform administration is modeled as a typed `PlayerRole` (`player` | `admin`) directly on `Player` rather than a separate `User` model or multi-table RBAC, and **Admin** removal of a **Player** is implemented as a reversible **Ban** (`banned_at`, optional `ban_reason`) rather than hard deletion. Because `laravel-rust` uses a single `Authenticatable` session guard and every completed **Match**, **Seat**, and leaderboard entry references `players.id`, keeping one `Player` entity preserves all-time stats and **Match** history while avoiding orphaned foreign keys.

## Considered Options

- **Soft-deletes (`deleted_at`) or hard deletion**: Hard deletion cascades or breaks historical **Match** rosters and stats; generic soft-deletes obscure the platform's moderation intent and complicate unbanning.
- **Separate RBAC tables (`roles`, `permissions`, `player_roles`)**: Unnecessary indirection for two fixed platform roles (`player` and `admin`) on a LAN party platform.
- **Auto-forfeit active Match Seats on Ban**: Forces mid-turn game engine mutations across Wordy, Pusoy Dos, and Tongits; instead, banning invalidates sessions and removes the **Player** from open **Rooms**, leaving any active **Match** **Seat** for the **Room**'s **Host** to skip or forfeit.

## Consequences

- **Admin** privileges are strictly platform-scoped (**Player** CRUD and **Bans**), keeping **Room** configuration and **Match** management solely with the **Host**.
- Guardrails prevent self-ban, self-demotion, and banning or demoting the last remaining active **Admin**.
