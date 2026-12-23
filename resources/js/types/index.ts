import type { PlayingCardData } from '@/components/cards/types';

export type PlayerRole = 'player' | 'admin';

export interface AuthPlayer {
    id: number;
    username: string;
    role: PlayerRole;
    isBanned: boolean;
}

export interface AuthProps {
    player: AuthPlayer | null;
}

export type AdminRoleFilter = 'all' | 'player' | 'admin';
export type AdminStatusFilter = 'all' | 'active' | 'banned';

export interface AdminPlayerFilters {
    search: string | null;
    role: AdminRoleFilter;
    status: AdminStatusFilter;
    page: number;
}

export interface AdminPlayersSummary {
    totalCount: number;
    adminCount: number;
    bannedCount: number;
}

export interface AdminPlayerRow {
    id: number;
    username: string;
    role: PlayerRole;
    roleLabel: string;
    isBanned: boolean;
    bannedAt: string | null;
    banReason: string | null;
    createdAt: string;
    isSelf: boolean;
    canBan: boolean;
    canDemote: boolean;
}

export interface Paginated<T> {
    data: T[];
    current_page: number;
    last_page: number;
    per_page: number;
    total: number;
    prev_page_url: string | null;
    next_page_url: string | null;
}

export type GameKind = 'wordy' | 'pusoy_dos' | 'tongits';
export type RoomStatus = 'open' | 'closed';
export type RoomMembershipRole = 'seated' | 'spectator';
export type MatchStatus = 'active' | 'completed' | 'aborted';
export type SeatStatus = 'active' | 'forfeited';
export type SeatOutcome = 'win' | 'loss' | 'forfeited' | 'tongits_win' | 'burned' | 'fold';

export interface WordySettings {
    rack_size: number;
    round_seconds: number;
    target_wins: number;
}

export interface PusoyDosSettings {
    flush_tiebreak: 'rank_first' | 'suit_first';
    straight_order: 'ace_high' | 'ace_low';
    bombs_enabled: boolean;
    end_mode: 'first_out' | 'play_to_last';
}

export interface TongitsSettings {
    jackpot_mode: boolean;
}

export interface RoomSettings {
    wordy: WordySettings;
    pusoy_dos: PusoyDosSettings;
    tongits: TongitsSettings;
}

export interface RoomMemberView {
    id: number;
    playerId: number;
    username: string;
    role: RoomMembershipRole;
    isHost: boolean;
    joinedAt: string;
}

export interface SeatView {
    id: number;
    playerId: number;
    username: string;
    seatOrder: number;
    status: SeatStatus;
    placement: number | null;
    outcome: SeatOutcome | null;
    isCurrentTurn: boolean;
    isFinished: boolean;
    canSkip: boolean;
    canForfeit: boolean;
}

export interface RoomMessageSummary {
    id: number;
    playerId: number;
    username: string;
    body: string;
    createdAt: string;
}

export interface RoomView {
    id: number;
    code: string;
    status: RoomStatus;
    hostId: number;
    host: AuthPlayer;
    selectedGame: GameKind;
    selectedGameLabel: string;
    settings: RoomSettings;
    members: RoomMemberView[];
    minPlayers: number;
    maxPlayers: number;
}

export type PusoyDosSeatAction = 'played' | 'passed' | 'skipped' | 'forfeited';

export interface PusoyDosTrick {
    leadSeatId: number;
    lastSeatId: number;
    lastComboLabel: string;
    lastCategory: string;
    lastCards: PlayingCardData[];
    playCount: number;
    consecutivePasses: number;
    passedSeatIds: number[];
}

export interface PusoyDosActionEvent {
    seatId: number;
    action: string;
    label: string;
    cards: PlayingCardData[];
}

export interface PusoyDosStandingEntry {
    seatId: number;
    playerId: number;
    placement: number;
    outcome: SeatOutcome;
    cardsRemaining: number;
    highestCard: PlayingCardData | null;
}

export interface PusoyDosPublicState {
    phase: string;
    rules: PusoyDosSettings;
    excludedCards: PlayingCardData[];
    openingCard: PlayingCardData;
    mustIncludeCard: PlayingCardData | null;
    currentSeatId: number | null;
    controlSeatId: number | null;
    trick: PusoyDosTrick | null;
    seatCardCounts: Record<string, number>;
    seatLastActions: Record<string, PusoyDosSeatAction>;
    finishedSeatIds: number[];
    events: PusoyDosActionEvent[];
    standings: PusoyDosStandingEntry[];
}

export type WordyPhase = 'playing' | 'between_rounds' | 'completed';

export type WordyInvalidReason = 'empty' | 'invalid_characters' | 'too_short' | 'not_in_rack' | 'not_in_wordlist';

export type WordyTieReason = 'no_valid_words' | 'tied_longest';

export interface WordySubmissionResult {
    playerId: number;
    word: string;
    length: number;
    isValid: boolean;
    isWinner: boolean;
    invalidReason: WordyInvalidReason | null;
}

export interface WordyRoundResult {
    roundNumber: number;
    rack: string[];
    winnerPlayerId: number | null;
    winningWord: string | null;
    isTied: boolean;
    tieReason: WordyTieReason | null;
    results: WordySubmissionResult[];
}

export interface WordyStandingsEntry {
    playerId: number;
    score: number;
    placement: number;
    isForfeited: boolean;
    outcome: SeatOutcome;
}

export interface WordyPublicState {
    phase: WordyPhase;
    roundNumber: number;
    rack: string[];
    settings: WordySettings;
    roundStartedAtMs: number;
    roundEndsAtMs: number;
    graceEndsAtMs: number;
    nextRoundAtMs: number | null;
    scores: Record<string, number>;
    activePlayerIds: number[];
    lockedPlayerIds: number[];
    submittedCount: number;
    readyPlayerIds: number[];
    lastRound: WordyRoundResult | null;
    winnerPlayerId: number | null;
    standings: WordyStandingsEntry[];
}

export interface WordyMySubmission {
    word: string;
    locked: boolean;
}

export type TongitsMeldKind = 'set' | 'run';
export type TongitsPhase = 'playing' | 'fighting' | 'hand_over' | 'completed';
export type TongitsTurnPhase = 'draw' | 'play';
export type TongitsFightResponse = 'pending' | 'challenge' | 'fold';

export interface TongitsSecretMeld {
    kind: TongitsMeldKind;
    cards: PlayingCardData[];
}

export interface TongitsFightState {
    callerSeatId: number;
    callerPlayerId: number;
    responses: Record<string, TongitsFightResponse>;
    responseOrder: number[];
}

export interface TongitsHandHistoryEntry {
    handNumber: number;
    winnerSeatId: number;
    winnerPlayerId: number;
    winMethod: string;
    winReason: string | null;
    turnCount: number;
    burnedSeatIds: number[];
}

export interface TongitsExposedMeld {
    id: string;
    ownerSeatId: number;
    kind: TongitsMeldKind;
    cards: PlayingCardData[];
}

export interface TongitsSeatPublic {
    seatId: number;
    playerId: number;
    status: SeatStatus;
    handCount: number;
    fightBlocked: boolean;
    turnsTaken: number;
    exposedMeldCount: number;
    isDealer: boolean;
    isBurned: boolean;
}

export interface TongitsActionRecord {
    seatId: number;
    action: string;
    label: string;
    cards: PlayingCardData[];
}

export interface TongitsStandingEntry {
    seatId: number;
    playerId: number;
    placement: number;
    outcome: SeatOutcome;
    handCount: number;
    deadwood: number;
    isBurned: boolean;
    secretMelds: TongitsSecretMeld[];
    deadwoodCards: PlayingCardData[];
    revealed: boolean;
    fightRole: string | null;
}

export interface TongitsPublicState {
    phase: TongitsPhase;
    dealerSeatId: number;
    currentSeatId: number | null;
    turnPhase: TongitsTurnPhase;
    stockCount: number;
    discardPileTop: PlayingCardData | null;
    discardPileCount: number;
    discardHistory: PlayingCardData[];
    exposedMelds: TongitsExposedMeld[];
    seats: TongitsSeatPublic[];
    lastStockDrawerSeatId: number | null;
    lastAction: TongitsActionRecord | null;
    events: TongitsActionRecord[];
    winnerSeatId: number | null;
    winnerPlayerId: number | null;
    winMethod: string | null;
    winReason: string | null;
    turnCount: number;
    jackpotMode: boolean;
    handNumber: number;
    streakPlayerId: number | null;
    streakSeatId: number | null;
    streakCount: number;
    handHistory: TongitsHandHistoryEntry[];
    lastHandBurnedSeatIds: number[];
    fight: TongitsFightState | null;
    standings: TongitsStandingEntry[];
}

export interface ActiveMatchBase {
    id: number;
    gameLabel: string;
    status: MatchStatus;
    currentSeatId: number | null;
    winnerPlayerId: number | null;
    startedAt: string;
    seats: SeatView[];
}

export type ActiveMatchProjection =
    | (ActiveMatchBase & { game: 'wordy'; state: WordyPublicState; mySubmission: WordyMySubmission | null })
    | (ActiveMatchBase & { game: 'pusoy_dos'; state: PusoyDosPublicState; myHand: PlayingCardData[] | null })
    | (ActiveMatchBase & { game: 'tongits'; state: TongitsPublicState; myHand: PlayingCardData[] | null });

export type CompletedMatchProjection =
    | { game: 'wordy'; matchId: number; state: WordyPublicState; seats: SeatView[] }
    | {
          game: 'pusoy_dos';
          matchId: number;
          winnerPlayerId: number | null;
          seats: SeatView[];
          standings: PusoyDosStandingEntry[];
          endedAt: string | null;
      }
    | {
          game: 'tongits';
          matchId: number;
          winnerPlayerId: number | null;
          winnerUsername: string | null;
          winMethod: string | null;
          winReason: string | null;
          turnCount: number;
          jackpotMode: boolean;
          handNumber: number;
          streakCount: number;
          seats: SeatView[];
          standings: TongitsStandingEntry[];
          endedAt: string | null;
      };

export type StatsPeriod = 'all' | 'today';

export interface MatchPlayerSummary {
    playerId: number;
    username: string;
    placement: number | null;
    outcome: SeatOutcome | null;
    isWinner: boolean;
}

export interface RecentMatchView {
    id: number;
    game: GameKind;
    gameLabel: string;
    roomCode: string;
    winnerId: number | null;
    winnerUsername: string | null;
    playerCount: number;
    endedAt: string;
    players: MatchPlayerSummary[];
}

export interface PusoyDosBestHandRow {
    id: number;
    rank: number;
    category: string;
    categoryLabel: string;
    rankScore: number;
    cards: PlayingCardData[];
    playerId: number;
    username: string;
    achievedAt: string;
}

export interface TongitsBestMeldRow {
    id: number;
    rank: number;
    kind: TongitsMeldKind;
    size: number;
    cards: PlayingCardData[];
    playerId: number;
    username: string;
    achievedAt: string;
}
