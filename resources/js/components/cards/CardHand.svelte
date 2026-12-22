<script lang="ts">
    import { ArrowUpDown } from '@lucide/svelte';
    import PlayingCard from './PlayingCard.svelte';
    import {
        cardKey,
        sortCardsByRank,
        sortCardsBySuit,
        type CardRankOrder,
        type CardSize,
        type PlayingCardData,
    } from './types';

    interface Props {
        cards: PlayingCardData[];
        selectedKeys?: string[];
        disabled?: boolean;
        mustIncludeKey?: string | null;
        size?: CardSize;
        maxSelectable?: number;
        rankOrder?: CardRankOrder;
    }

    let {
        cards,
        selectedKeys = $bindable<string[]>([]),
        disabled = false,
        mustIncludeKey = null,
        size = 'md',
        maxSelectable = 5,
        rankOrder = 'pusoy',
    }: Props = $props();

    let sortMode = $state<'rank' | 'suit'>('rank');

    const sortedCards = $derived(
        sortMode === 'rank'
            ? sortCardsByRank(cards, rankOrder)
            : sortCardsBySuit(cards, rankOrder),
    );

    function toggleCard(key: string) {
        if (disabled) return;
        if (selectedKeys.includes(key)) {
            selectedKeys = selectedKeys.filter((k) => k !== key);
        } else if (selectedKeys.length < maxSelectable) {
            selectedKeys = [...selectedKeys, key];
        }
    }

    function fanRotation(index: number, total: number): string {
        if (total <= 1) return '0deg';
        const mid = (total - 1) / 2;
        const spread = Math.min(1.6, 14 / total);
        return `${((index - mid) * spread).toFixed(2)}deg`;
    }

    function cardMarginLeft(index: number, total: number): string {
        if (index === 0) return '0px';
        if (total <= 6) return '-10px';
        if (total <= 10) return '-20px';
        return '-28px';
    }
</script>

<div class="flex flex-col gap-2.5">
    <div class="flex flex-wrap items-center justify-between gap-2 px-1">
        <div class="inline-flex items-center rounded-md border bg-background/80 p-0.5 text-xs">
            <button
                type="button"
                onclick={() => (sortMode = 'rank')}
                class="inline-flex items-center gap-1 rounded px-2 py-1 font-medium transition-colors {sortMode ===
                'rank'
                    ? 'bg-primary text-primary-foreground'
                    : 'text-muted-foreground hover:text-foreground'}"
            >
                <ArrowUpDown class="size-3" aria-hidden="true" />
                Rank
            </button>
            <button
                type="button"
                onclick={() => (sortMode = 'suit')}
                class="rounded px-2 py-1 font-medium transition-colors {sortMode === 'suit'
                    ? 'bg-primary text-primary-foreground'
                    : 'text-muted-foreground hover:text-foreground'}"
            >
                Suit
            </button>
        </div>

        <div class="text-muted-foreground text-xs font-medium">
            {cards.length} card{cards.length === 1 ? '' : 's'} · {selectedKeys.length} selected
        </div>
    </div>

    <div
        class="flex min-h-[122px] items-end justify-start overflow-x-auto px-3 pt-6 pb-3 sm:min-h-[140px] sm:justify-center"
        role="group"
        aria-label="Your playing hand"
    >
        {#each sortedCards as card, index (cardKey(card))}
            <div
                class="shrink-0 transition-all duration-150 hover:z-30 {selectedKeys.includes(
                    cardKey(card),
                )
                    ? 'z-20'
                    : 'z-10'}"
                style:margin-left={cardMarginLeft(index, sortedCards.length)}
                style:transform={`rotate(${selectedKeys.includes(cardKey(card)) ? '0deg' : fanRotation(index, sortedCards.length)})`}
            >
                <PlayingCard
                    {card}
                    {size}
                    interactive={!disabled}
                    {disabled}
                    selected={selectedKeys.includes(cardKey(card))}
                    highlighted={mustIncludeKey === cardKey(card)}
                    onclick={() => toggleCard(cardKey(card))}
                />
            </div>
        {/each}
    </div>
</div>
