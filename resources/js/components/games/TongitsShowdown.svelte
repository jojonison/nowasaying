<script lang="ts">
    import { Flame } from '@lucide/svelte';
    import { PlayingCard, cardKey } from '@/components/cards';
    import { Badge } from '@/components/ui/badge';
    import type { SeatView, TongitsStandingEntry } from '@/types';

    interface Props {
        standings: TongitsStandingEntry[];
        seats: SeatView[];
        winnerSeatId?: number | null;
        winnerPlayerId?: number | null;
        winReason?: string | null;
        variant: 'hand' | 'match';
    }

    let {
        standings,
        seats,
        winnerSeatId = null,
        winnerPlayerId = null,
        winReason = null,
        variant,
    }: Props = $props();

    function seatName(seatId: number): string {
        return seats.find((s) => s.id === seatId)?.username ?? `Seat #${seatId}`;
    }

    function isWinner(entry: TongitsStandingEntry): boolean {
        if (winnerSeatId !== null) return entry.seatId === winnerSeatId;
        if (winnerPlayerId !== null) return entry.playerId === winnerPlayerId;
        return entry.placement === 1;
    }
</script>

<ol class="flex flex-col gap-2 text-sm">
    {#each standings as entry (entry.seatId)}
        <li
            class="flex flex-col gap-2 rounded-xl border p-3 {variant === 'match'
                ? 'bg-background/80'
                : 'bg-background/90'}"
        >
            <div class="flex flex-wrap items-center justify-between gap-2">
                <div class="flex flex-wrap items-center gap-2">
                    <span class="font-mono text-xs font-semibold">#{entry.placement}</span>
                    <span class="font-semibold">{seatName(entry.seatId)}</span>
                    {#if isWinner(entry)}
                        <Badge class="h-5 bg-amber-500 px-1.5 text-[10px] text-zinc-950 hover:bg-amber-500">
                            {variant === 'match' ? 'Next Dealer' : 'Winner'}
                        </Badge>
                    {/if}
                    {#if entry.outcome === 'tongits_win'}
                        <Badge variant="default" class="h-5 px-1.5 text-[10px]">Tongits</Badge>
                    {:else if entry.isBurned || entry.outcome === 'burned'}
                        <Badge variant="destructive" class="h-5 gap-1 px-1.5 text-[10px]">
                            <Flame class="size-3" aria-hidden="true" />
                            Burned
                        </Badge>
                    {:else if entry.outcome === 'fold'}
                        <Badge variant="secondary" class="h-5 px-1.5 text-[10px]">
                            {variant === 'match' ? 'Folded' : 'Folded (Hidden)'}
                        </Badge>
                    {:else if entry.outcome === 'forfeited'}
                        <Badge variant="destructive" class="h-5 px-1.5 text-[10px]">Forfeited</Badge>
                    {/if}
                </div>
                <span class="text-xs {entry.revealed ? 'font-mono font-semibold' : 'text-muted-foreground'}">
                    {#if entry.revealed}
                        {#if variant === 'match'}
                            {entry.handCount} card{entry.handCount === 1 ? '' : 's'} · {entry.deadwood} deadwood
                        {:else}
                            {entry.deadwood} deadwood
                        {/if}
                    {:else if variant === 'match' && winReason === 'tongits'}
                        {entry.handCount} card{entry.handCount === 1 ? '' : 's'} · {entry.deadwood} deadwood
                    {:else}
                        {entry.handCount} card{entry.handCount === 1 ? '' : 's'} hidden
                    {/if}
                </span>
            </div>

            {#if entry.revealed && (entry.secretMelds.length > 0 || entry.deadwoodCards.length > 0)}
                <div class="flex flex-wrap items-start gap-2.5">
                    {#each entry.secretMelds as meld, mIdx (mIdx)}
                        <div class="bg-muted/40 flex flex-col gap-1 rounded-lg border p-2">
                            <span class="text-muted-foreground text-[10px] font-semibold uppercase">
                                Secret {meld.kind} (0)
                            </span>
                            <div class="flex flex-wrap gap-1">
                                {#each meld.cards as card (cardKey(card))}
                                    <PlayingCard {card} size="sm" />
                                {/each}
                            </div>
                        </div>
                    {/each}
                    {#if entry.deadwoodCards.length > 0}
                        <div class="flex flex-col gap-1 rounded-lg border border-dashed p-2">
                            <span class="text-muted-foreground text-[10px] font-semibold uppercase">
                                Deadwood ({entry.deadwood})
                            </span>
                            <div class="flex flex-wrap gap-1">
                                {#each entry.deadwoodCards as card (cardKey(card))}
                                    <PlayingCard {card} size="sm" />
                                {/each}
                            </div>
                        </div>
                    {/if}
                </div>
            {/if}
        </li>
    {/each}
</ol>
