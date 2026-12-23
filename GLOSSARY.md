# Nowasaying

A LAN party game platform where friends gather in shared rooms to play card and word games together and track all-time stats.

## Language

### Platform

**Player**:
A person with a persistent local profile on the platform whose **Match** history and stats are tracked across sessions.
_Avoid_: User, account, member, guest

**Room**:
A persistent gathering space on the LAN where **Players** assemble to play **Matches** of different **Games** back-to-back.
_Avoid_: Lobby, table, session, channel

**Host**:
The **Player** in a **Room** who selects the next **Game**, configures its rules, and manages **Seats** during an active **Match**.
_Avoid_: Owner, leader, creator

**Admin**:
A **Player** with platform-wide privileges to manage **Player** profiles, roles, and **Bans**, distinct from a **Room**'s **Host**.
_Avoid_: Moderator, superuser, operator, owner

**Ban**:
A reversible suspension placed by an **Admin** on a **Player**, locking them out of the platform and open **Rooms** while preserving their **Match** history and stats.
_Avoid_: Delete, kick, block, deactivate

**Game**:
One of the playable titles offered by the platform (Wordy, Pusoy Dos, or Tongits).
_Avoid_: Mode, mini-game, title

**Match**:
A single play session of one **Game** launched inside a **Room** from start to final winner.
_Avoid_: Game session, playthrough, round

**Seat**:
A **Player**'s live position in an active **Match**, held across temporary disconnects until the **Player** reconnects or the **Host** forfeits or removes them. A **Player** whose **Seat** is forfeited and who is no longer in the **Room** cannot re-enter until that **Match** ends.
_Avoid_: Slot, connection, participant

**Spectator**:
A **Player** who joins a **Room** during an active **Match**, able to view public table state without seeing private hands and automatically seated for the next **Match**.
_Avoid_: Viewer, observer, watcher

### Wordy

**Rack**:
The set of single-use letters (default 17, including 5–7 vowels) dealt at the start of a **Wordy** round.
_Avoid_: Hand, letter pool, tray

**Submission**:
The single final word a **Player** enters for a **Wordy** round, kept hidden until the timer ends and judged against the **Rack** and **Wordlist**.
_Avoid_: Answer, guess, entry

**Wordlist**:
A dictionary of valid words used to judge **Submissions** in a **Wordy** round.
_Avoid_: Dictionary, lexicon, word bank

**Tied Round**:
A **Wordy** round where multiple **Players** tie for the longest valid **Submission**, or none are valid, awarding no round win.
_Avoid_: Draw, push, stalemate

### Pusoy Dos

**Excluded Cards**:
Cards randomly removed from the 52-card deck before dealing (when player count is not 4) and revealed face-up to all **Players** so every **Seat** starts with an equal hand.
_Avoid_: Burned cards, dead cards, removed deck

**Trick**:
A sequence of escalating plays of the same combination size, cleared when every other active **Player** passes consecutively.
_Avoid_: Round, pile, turn cycle

**Control**:
The right to lead any legal combination at the start of a new **Trick**, held initially by the **Player** with the lowest dealt card and then by whoever won the previous **Trick**.
_Avoid_: Lead, priority, initiative

### Tongits

**Stock**:
The face-down pile of remaining undealt cards (15 in 3-player, 27 in 2-player) from which **Players** draw on their turn.
_Avoid_: Deck, draw pile, talon

**Discard Pile**:
The face-up pile of cards discarded at the end of each turn, whose top card may be taken only to immediately expose a new **Meld**.
_Avoid_: Trash, graveyard, dump pile

**Meld**:
A valid card group—either a set of 3–4 same-rank cards or a same-suit consecutive run of 3+ cards with Ace low (`A-2-3`)—exposed face-up on the table or held as a **Secret Meld**.
_Avoid_: Bahay, combo, group

**Secret Meld**:
A valid **Meld** kept hidden in a **Player**'s hand that counts as zero **Deadwood** at showdown, without satisfying the exposed-**Meld** requirement against being **Burned**.
_Avoid_: Hidden meld, concealed set

**Sapaw**:
Laying off one or more matching cards from your hand onto any exposed **Meld** on the table, blocking that **Meld**'s owner from calling **Fight** on their next turn.
_Avoid_: Lay off, attach, extend

**Fight**:
A **Player**'s declaration before drawing (requiring at least one exposed **Meld** and no recent **Sapaw** against them) forcing opponents to either challenge in a **Deadwood** showdown or fold.
_Avoid_: Draw, laban, call, knock

**Deadwood**:
Unmelded cards remaining in a **Player**'s hand at showdown, scored as Ace = 1, 2–10 = face value, and J/Q/K = 10 (lowest total wins).
_Avoid_: Points, penalty, score

**Burned**:
The state of a **Player** who has zero exposed **Melds** when the **Stock** empties, causing an automatic loss against any non-**Burned** **Player**.
_Avoid_: Sunog, busted, disqualified

**Tongits**:
Emptying your entire hand by melding, **Sapaw**-ing, and/or discarding your last card for an immediate win.
_Avoid_: Gin, rummy, out
