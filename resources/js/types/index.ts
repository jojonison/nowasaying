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
