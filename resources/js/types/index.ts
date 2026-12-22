export interface AuthPlayer {
    id: number;
    username: string;
}

export interface AuthProps {
    player: AuthPlayer | null;
}
