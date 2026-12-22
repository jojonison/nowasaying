import type { PlayingCardData } from '@/components/cards/types';

export interface AuthPlayer {
    id: number;
    username: string;
}

export interface AuthProps {
    player: AuthPlayer | null;
}

export type GameKind = 'wordy' | 'pusoy_dos' | 'tongits';
export type RoomStatus = 'open' | 'closed';
export type RoomMembershipRole = 'seated' | 'spectator';
export type MatchStatus = 'active' | 'completed' | 'aborted';
export type SeatStatus = 'active' | 'forfeited';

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

export interface RoomDirectoryEntry {
    id: number;
    code: string;
    hostUsername: string;
    playerCount: number;
    selectedGame: GameKind;
    selectedGameLabel: string;
    hasActiveMatch: boolean;
    activeMatchGame: GameKind | null;
    activeMatchGameLabel: string | null;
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
    outcome: string | null;
    isCurrentTurn: boolean;
}

export interface ActiveMatchView {
    id: number;
    game: GameKind;
    gameLabel: string;
    status: MatchStatus;
    currentSeatId: number | null;
    winnerPlayerId: number | null;
    startedAt: string;
    seats: SeatView[];
    state: Record<string, unknown>;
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
    activeMatch: ActiveMatchView | null;
    minPlayers: number;
    maxPlayers: number;
}

export type PusoyDosSeatAction = 'played' | 'passed' | 'skipped' | 'forfeited';

export interface PusoyDosTrick {
    lead_seat_id: number;
    last_seat_id: number;
    last_combo_label: string;
    last_category: string;
    last_cards: PlayingCardData[];
    play_count: number;
    consecutive_passes: number;
    passed_seat_ids: number[];
}

export interface PusoyDosActionEvent {
    seat_id: number;
    action: string;
    label: string;
    cards: PlayingCardData[];
}

export interface PusoyDosStandingEntry {
    seat_id: number;
    player_id: number;
    placement: number;
    outcome: string;
    cards_remaining: number;
    highest_card: PlayingCardData | null;
}

export interface PusoyDosPublicState {
    phase: string;
    rules: PusoyDosSettings;
    excluded_cards: PlayingCardData[];
    opening_card: PlayingCardData;
    must_include_card: PlayingCardData | null;
    current_seat_id: number | null;
    control_seat_id: number | null;
    trick: PusoyDosTrick | null;
    seat_card_counts: Record<string, number>;
    seat_last_actions: Record<string, PusoyDosSeatAction>;
    finished_seat_ids: number[];
    events: PusoyDosActionEvent[];
    standings: PusoyDosStandingEntry[];
}

export interface CompletedStandingView {
    seatId: number;
    playerId: number;
    username: string;
    placement: number;
    outcome: string;
    cardsRemaining: number;
    highestCard: PlayingCardData | null;
}

export interface CompletedPusoyDosView {
    matchId: number;
    winnerPlayerId: number | null;
    standings: CompletedStandingView[];
    endedAt: string | null;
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
    outcome: string;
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

export interface CompletedWordyMatchView {
    id: number;
    state: WordyPublicState;
    seats: SeatView[];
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
    caller_seat_id: number;
    caller_player_id: number;
    responses: Record<string, TongitsFightResponse>;
    response_order: number[];
}

export interface TongitsHandHistoryEntry {
    hand_number: number;
    winner_seat_id: number;
    winner_player_id: number;
    win_method: string;
    win_reason: string | null;
    turn_count: number;
    burned_seat_ids: number[];
}

export interface TongitsExposedMeld {
    id: string;
    owner_seat_id: number;
    kind: TongitsMeldKind;
    cards: PlayingCardData[];
}

export interface TongitsSeatPublic {
    seat_id: number;
    player_id: number;
    status: SeatStatus;
    hand_count: number;
    fight_blocked: boolean;
    turns_taken: number;
    exposed_meld_count: number;
    is_dealer: boolean;
    is_burned: boolean;
}

export interface TongitsActionRecord {
    seat_id: number;
    action: string;
    label: string;
    cards: PlayingCardData[];
}

export interface TongitsStandingEntry {
    seat_id: number;
    player_id: number;
    placement: number;
    outcome: string;
    hand_count: number;
    deadwood: number;
    is_burned: boolean;
    secret_melds: TongitsSecretMeld[];
    deadwood_cards: PlayingCardData[];
    revealed: boolean;
    fight_role: string | null;
}

export interface TongitsPublicState {
    phase: TongitsPhase;
    dealer_seat_id: number;
    current_seat_id: number | null;
    turn_phase: TongitsTurnPhase;
    stock_count: number;
    discard_pile_top: PlayingCardData | null;
    discard_pile_count: number;
    discard_history: PlayingCardData[];
    exposed_melds: TongitsExposedMeld[];
    seats: TongitsSeatPublic[];
    last_stock_drawer_seat_id: number | null;
    last_action: TongitsActionRecord | null;
    events: TongitsActionRecord[];
    winner_seat_id: number | null;
    winner_player_id: number | null;
    win_method: string | null;
    win_reason: string | null;
    turn_count: number;
    jackpot_mode: boolean;
    hand_number: number;
    streak_player_id: number | null;
    streak_seat_id: number | null;
    streak_count: number;
    hand_history: TongitsHandHistoryEntry[];
    last_hand_burned_seat_ids: number[];
    fight: TongitsFightState | null;
    standings: TongitsStandingEntry[];
}

export interface CompletedTongitsStandingView {
    seatId: number;
    playerId: number;
    username: string;
    placement: number;
    outcome: string;
    handCount: number;
    deadwood: number;
    isBurned: boolean;
    secretMelds: TongitsSecretMeld[];
    deadwoodCards: PlayingCardData[];
    revealed: boolean;
    fightRole: string | null;
}

export interface CompletedTongitsView {
    matchId: number;
    winnerPlayerId: number | null;
    winnerUsername: string | null;
    winMethod: string | null;
    winReason: string | null;
    turnCount: number;
    jackpotMode: boolean;
    handNumber: number;
    streakCount: number;
    standings: CompletedTongitsStandingView[];
    endedAt: string | null;
}

export type StatsPeriod = 'all' | 'today';
export type StatsTab = 'overall' | 'wordy' | 'pusoy_dos' | 'tongits';

export interface MatchPlayerSummary {
    playerId: number;
    username: string;
    placement: number | null;
    outcome: string | null;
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

export interface OverallSummary {
    totalMatches: number;
    activePlayers: number;
    wordyMatches: number;
    pusoyDosMatches: number;
    tongitsMatches: number;
}

export interface OverallLeaderboardRow {
    rank: number;
    playerId: number;
    username: string;
    matchesPlayed: number;
    wins: number;
    winRate: number;
}

export interface OverallStatsView {
    summary: OverallSummary;
    leaderboard: OverallLeaderboardRow[];
    recentMatches: RecentMatchView[];
}

export interface WordySummary {
    totalMatches: number;
    totalSubmissions: number;
    totalValidSubmissions: number;
    avgValidWordLength: number;
    validAccuracyPct: number;
}

export interface WordyLeaderboardRow {
    rank: number;
    playerId: number;
    username: string;
    matchWins: number;
    matchesPlayed: number;
    roundWins: number;
    validSubmissions: number;
    totalSubmissions: number;
    avgValidWordLength: number;
    validAccuracyPct: number;
}

export interface WordyLongestWordRow {
    rank: number;
    word: string;
    length: number;
    playerId: number;
    username: string;
    achievedAt: string;
}

export interface WordyStatsView {
    summary: WordySummary;
    leaderboard: WordyLeaderboardRow[];
    topLongestWords: WordyLongestWordRow[];
}

export interface PlayerOverallRecord {
    matchesPlayed: number;
    wins: number;
    losses: number;
    winRate: number;
}

export interface PlayerGameBreakdown {
    game: GameKind;
    gameLabel: string;
    matchesPlayed: number;
    wins: number;
    winRate: number;
}

export interface PlayerWordyHighlights {
    matchesPlayed: number;
    matchWins: number;
    roundWins: number;
    longestValidWord: string | null;
    longestValidWordLength: number | null;
    avgValidWordLength: number;
    validSubmissions: number;
    totalSubmissions: number;
    validAccuracyPct: number;
}

export interface PusoyDosSummary {
    totalMatches: number;
    totalFiveCardHands: number;
    avgCardsRemainingOnLoss: number;
}

export interface PusoyDosLeaderboardRow {
    rank: number;
    playerId: number;
    username: string;
    matchesPlayed: number;
    wins: number;
    winRate: number;
    avgCardsRemainingOnLoss: number;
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

export interface PusoyDosStatsView {
    summary: PusoyDosSummary;
    leaderboard: PusoyDosLeaderboardRow[];
    topBestHands: PusoyDosBestHandRow[];
}

export interface PlayerPusoyDosHighlights {
    matchesPlayed: number;
    wins: number;
    winRate: number;
    avgCardsRemainingOnLoss: number;
    bestHand: PusoyDosBestHandRow | null;
}

export interface TongitsSummary {
    totalMatches: number;
    totalTongitsWins: number;
    totalFightWins: number;
    totalBurns: number;
    fastestTongitsTurns: number | null;
}

export interface TongitsLeaderboardRow {
    rank: number;
    playerId: number;
    username: string;
    matchesPlayed: number;
    matchWins: number;
    winRate: number;
    tongitsWins: number;
    fightWins: number;
    stockOutWins: number;
    timesBurned: number;
    longestWinStreak: number;
}

export interface TongitsFastestWinRow {
    rank: number;
    matchId: number;
    turnCount: number;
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

export interface TongitsStatsView {
    summary: TongitsSummary;
    leaderboard: TongitsLeaderboardRow[];
    fastestTongits: TongitsFastestWinRow[];
    bestSets: TongitsBestMeldRow[];
    longestRuns: TongitsBestMeldRow[];
}

export interface PlayerTongitsHighlights {
    matchesPlayed: number;
    wins: number;
    winRate: number;
    tongitsWins: number;
    fightWins: number;
    timesBurned: number;
    longestWinStreak: number;
    fastestTongitsTurns: number | null;
    bestMeld: TongitsBestMeldRow | null;
}
