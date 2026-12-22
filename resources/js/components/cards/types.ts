export type Suit = 'C' | 'S' | 'H' | 'D';
export type Rank = '2' | '3' | '4' | '5' | '6' | '7' | '8' | '9' | '10' | 'J' | 'Q' | 'K' | 'A';

export interface PlayingCardData {
    rank: Rank;
    suit: Suit;
}

export type CardSize = 'sm' | 'md' | 'lg';
export type CardRankOrder = 'pusoy' | 'ace-low';

export const SUIT_SYMBOL: Record<Suit, string> = {
    C: '♣',
    S: '♠',
    H: '♥',
    D: '♦',
};

export const SUIT_NAME: Record<Suit, string> = {
    C: 'Clubs',
    S: 'Spades',
    H: 'Hearts',
    D: 'Diamonds',
};

export const PUSOY_RANK_ORDER: Record<Rank, number> = {
    '3': 0,
    '4': 1,
    '5': 2,
    '6': 3,
    '7': 4,
    '8': 5,
    '9': 6,
    '10': 7,
    J: 8,
    Q: 9,
    K: 10,
    A: 11,
    '2': 12,
};

export const ACE_LOW_RANK_ORDER: Record<Rank, number> = {
    A: 1,
    '2': 2,
    '3': 3,
    '4': 4,
    '5': 5,
    '6': 6,
    '7': 7,
    '8': 8,
    '9': 9,
    '10': 10,
    J: 11,
    Q: 12,
    K: 13,
};

export const PUSOY_SUIT_ORDER: Record<Suit, number> = {
    C: 0,
    S: 1,
    H: 2,
    D: 3,
};

function rankOrderTable(rankOrder: CardRankOrder): Record<Rank, number> {
    return rankOrder === 'ace-low' ? ACE_LOW_RANK_ORDER : PUSOY_RANK_ORDER;
}

export function cardKey(card: PlayingCardData): string {
    return `${card.rank}${card.suit}`;
}

export function formatCard(card: PlayingCardData): string {
    return `${card.rank}${SUIT_SYMBOL[card.suit]}`;
}

export function isRedSuit(suit: Suit): boolean {
    return suit === 'H' || suit === 'D';
}

export function sortCardsByRank(cards: PlayingCardData[], rankOrder: CardRankOrder = 'pusoy'): PlayingCardData[] {
    const order = rankOrderTable(rankOrder);
    return [...cards].sort((a, b) => {
        const rankDiff = order[a.rank] - order[b.rank];
        return rankDiff !== 0 ? rankDiff : PUSOY_SUIT_ORDER[a.suit] - PUSOY_SUIT_ORDER[b.suit];
    });
}

export function sortCardsBySuit(cards: PlayingCardData[], rankOrder: CardRankOrder = 'pusoy'): PlayingCardData[] {
    const order = rankOrderTable(rankOrder);
    return [...cards].sort((a, b) => {
        const suitDiff = PUSOY_SUIT_ORDER[a.suit] - PUSOY_SUIT_ORDER[b.suit];
        return suitDiff !== 0 ? suitDiff : order[a.rank] - order[b.rank];
    });
}

export function cardLabel(card: PlayingCardData): string {
    return `${card.rank} of ${SUIT_NAME[card.suit]}`;
}
