<script lang="ts">
    import { page, router } from '@inertiajs/svelte';
    import { Crown, Eye, Send, SkipForward, Sparkles, X } from '@lucide/svelte';
    import {
        CardBack,
        CardHand,
        PlayingCard,
        cardKey,
        formatCard,
        type PlayingCardData,
    } from '@/components/cards';
    import { Badge } from '@/components/ui/badge';
    import { Button } from '@/components/ui/button';
    import { playCardSnap, playTurnChime } from '@/lib/audio';
    import type {
        ActiveMatchView,
        PusoyDosPublicState,
        RoomMembershipRole,
    } from '@/types';

    interface Props {
        roomCode: string;
        activeMatch: ActiveMatchView;
        gameState: PusoyDosPublicState;
        myHand: PlayingCardData[] | null;
        mySeatId: number | null;
        myRole: RoomMembershipRole;
        onlineIds: number[];
    }

    let { roomCode, activeMatch, gameState, myHand, mySeatId, myRole, onlineIds }: Props = $props();

    let selectedKeys = $state<string[]>([]);
    let submitting = $state(false);
    let wasMyTurn = $state<boolean | null>(null);

    const pageErrors = $derived((page.props.errors as Record<string, string> | undefined) ?? {});
    const isSpectator = $derived(myRole === 'spectator' || mySeatId === null);
    const isMyTurn = $derived(
        mySeatId !== null && gameState.current_seat_id === mySeatId && gameState.phase === 'playing',
    );
    const hasFreeControl = $derived(isMyTurn && gameState.trick === null);
    const mustIncludeKey = $derived(
        isMyTurn && gameState.must_include_card ? cardKey(gameState.must_include_card) : null,
    );
    const currentTurnSeat = $derived(
        activeMatch.seats.find((s) => s.id === gameState.current_seat_id) ?? null,
    );
    const lastPlayedSeat = $derived(
        gameState.trick
            ? (activeMatch.seats.find((s) => s.id === gameState.trick?.last_seat_id) ?? null)
            : null,
    );
    const opponents = $derived(
        mySeatId === null
            ? activeMatch.seats
            : activeMatch.seats.filter((s) => s.id !== mySeatId),
    );
    const myHandKeys = $derived(new Set((myHand ?? []).map(cardKey)));

    // Prune stale selections whenever cards leave the hand after a play.
    $effect(() => {
        const filtered = selectedKeys.filter((k) => myHandKeys.has(k));
        if (filtered.length !== selectedKeys.length) {
            selectedKeys = filtered;
        }
    });

    // Play a soft chime when the turn transitions to this Player.
    $effect(() => {
        if (wasMyTurn === false && isMyTurn) {
            playTurnChime();
        }
        wasMyTurn = isMyTurn;
    });

    function seatCount(seatId: number): number {
        return gameState.seat_card_counts[String(seatId)] ?? 0;
    }

    function seatStanding(seatId: number) {
        return gameState.standings.find((s) => s.seat_id === seatId) ?? null;
    }

    function ordinal(n: number): string {
        if (n === 1) return '1st';
        if (n === 2) return '2nd';
        if (n === 3) return '3rd';
        return `${n}th`;
    }

    const myStanding = $derived(mySeatId !== null ? seatStanding(mySeatId) : null);

    function seatActionLabel(seatId: number): string | null {
        const action = gameState.seat_last_actions[String(seatId)];
        if (action === 'passed') return 'Passed';
        if (action === 'skipped') return 'Skipped';
        if (action === 'forfeited') return 'Forfeited';
        if (action === 'played') return 'Played';
        return null;
    }

    function isOnline(playerId: number): boolean {
        return onlineIds.includes(playerId);
    }

    function seatName(seatId: number): string {
        return activeMatch.seats.find((s) => s.id === seatId)?.username ?? `Seat #${seatId}`;
    }

    function playSelected() {
        if (!myHand || selectedKeys.length === 0 || !isMyTurn || submitting) return;
        const cards = myHand
            .filter((c) => selectedKeys.includes(cardKey(c)))
            .map((c) => ({ rank: c.rank, suit: c.suit }));
        if (cards.length === 0) return;

        submitting = true;
        router.post(
            `/rooms/${roomCode}/matches/${activeMatch.id}/pusoy-dos/play`,
            { cards },
            {
                preserveScroll: true,
                onSuccess: () => {
                    selectedKeys = [];
                    playCardSnap();
                },
                onFinish: () => {
                    submitting = false;
                },
            },
        );
    }

    function passTurn() {
        if (!isMyTurn || hasFreeControl || submitting) return;
        submitting = true;
        router.post(
            `/rooms/${roomCode}/matches/${activeMatch.id}/pusoy-dos/pass`,
            {},
            {
                preserveScroll: true,
                onSuccess: () => {
                    selectedKeys = [];
                },
                onFinish: () => {
                    submitting = false;
                },
            },
        );
    }
</script>

<div class="flex flex-col gap-4">
    <!-- Active house-rule badges -->
    <div class="flex flex-wrap items-center gap-1.5 text-xs" aria-label="Active table rules">
        <Badge variant="outline">
            Flush: {gameState.rules.flush_tiebreak === 'suit_first' ? 'Suit first' : 'Rank first'}
        </Badge>
        <Badge variant="outline">
            Straight: {gameState.rules.straight_order === 'ace_low' ? '2-3-4-5-6 high' : '10-J-Q-K-A high'}
        </Badge>
        <Badge variant={gameState.rules.bombs_enabled ? 'default' : 'outline'}>
            Bombs: {gameState.rules.bombs_enabled ? 'On' : 'Off'}
        </Badge>
        <Badge variant={gameState.rules.end_mode === 'play_to_last' ? 'secondary' : 'outline'}>
            {gameState.rules.end_mode === 'play_to_last' ? 'Play-to-Last' : 'First-Out'}
        </Badge>
    </div>

    <!-- Excluded Cards face-up bar -->
    {#if gameState.excluded_cards.length > 0}
        <div class="bg-muted/40 flex flex-col gap-2 rounded-xl border p-3">
            <div class="flex items-center justify-between gap-2 text-xs">
                <span class="font-semibold tracking-wide uppercase">
                    Excluded Cards ({gameState.excluded_cards.length})
                </span>
                <span class="text-muted-foreground">
                    Revealed face-up · lowest card in play: {formatCard(gameState.opening_card)}
                </span>
            </div>
            <div class="flex flex-wrap gap-1.5">
                {#each gameState.excluded_cards as card (cardKey(card))}
                    <PlayingCard {card} size="sm" />
                {/each}
            </div>
        </div>
    {/if}

    <!-- Opponents / public table seats -->
    <div class="grid gap-2.5 sm:grid-cols-2 md:grid-cols-3">
        {#each opponents as seat (seat.id)}
            <div
                class="flex items-center justify-between gap-3 rounded-xl border p-3 transition-colors {seat.isCurrentTurn
                    ? 'border-amber-500 bg-amber-500/10 shadow-xs'
                    : 'bg-card'} {seat.status === 'forfeited' ? 'opacity-60' : ''}"
            >
                <div class="min-w-0 flex-1">
                    <div class="flex items-center gap-1.5">
                        <span
                            class={isOnline(seat.playerId)
                                ? 'size-2 shrink-0 rounded-full bg-emerald-500'
                                : 'size-2 shrink-0 rounded-full bg-zinc-400'}
                        ></span>
                        <span class="truncate text-sm font-semibold">{seat.username}</span>
                    </div>
                    <div class="mt-1 flex flex-wrap items-center gap-1">
                        {#if seatStanding(seat.id)}
                            <Badge class="h-5 bg-amber-500 px-1.5 text-[10px] text-zinc-950 hover:bg-amber-500">
                                {ordinal(seatStanding(seat.id)?.placement ?? 0)}
                            </Badge>
                        {:else if seat.isCurrentTurn}
                            <Badge variant="default" class="h-5 px-1.5 text-[10px]">Turn</Badge>
                        {/if}
                        {#if gameState.control_seat_id === seat.id && gameState.trick === null && !seatStanding(seat.id)}
                            <Badge variant="secondary" class="h-5 gap-0.5 px-1.5 text-[10px]">
                                <Crown class="size-2.5" aria-hidden="true" />
                                Control
                            </Badge>
                        {/if}
                        {#if seat.status === 'forfeited'}
                            <Badge variant="destructive" class="h-5 px-1.5 text-[10px]">Forfeited</Badge>
                        {:else if !seatStanding(seat.id) && seatActionLabel(seat.id) === 'Passed'}
                            <Badge variant="outline" class="h-5 px-1.5 text-[10px]">Passed</Badge>
                        {:else if !seatStanding(seat.id) && seatActionLabel(seat.id) === 'Skipped'}
                            <Badge variant="outline" class="h-5 px-1.5 text-[10px]">Skipped</Badge>
                        {/if}
                    </div>
                </div>
                <CardBack size="sm" count={seatCount(seat.id)} />
            </div>
        {/each}
    </div>

    <!-- Center felt Trick area -->
    <div
        class="bg-felt text-felt-foreground relative flex min-h-[210px] flex-col items-center justify-center gap-4 rounded-2xl border border-emerald-900/40 px-4 py-6 shadow-inner"
    >
        <div class="flex flex-wrap items-center justify-center gap-2 text-xs">
            {#if isMyTurn}
                <Badge class="bg-amber-400 text-zinc-950 hover:bg-amber-400">
                    <Sparkles class="mr-1 size-3" aria-hidden="true" />
                    {hasFreeControl ? 'Your Turn · Free Control' : 'Your Turn'}
                </Badge>
            {:else if currentTurnSeat}
                <Badge variant="secondary" class="bg-white/15 text-white hover:bg-white/15">
                    Waiting on {currentTurnSeat.username}
                </Badge>
            {/if}
            {#if gameState.must_include_card && isMyTurn}
                <Badge class="bg-emerald-500 text-white hover:bg-emerald-500">
                    Opening lead must include {formatCard(gameState.must_include_card)}
                </Badge>
            {/if}
        </div>

        {#if gameState.trick}
            <div class="flex flex-col items-center gap-2.5">
                <div class="flex flex-wrap items-center justify-center gap-2">
                    {#each gameState.trick.last_cards as card (cardKey(card))}
                        <PlayingCard {card} size="lg" />
                    {/each}
                </div>
                <div class="text-center">
                    <p class="text-sm font-semibold">{gameState.trick.last_combo_label}</p>
                    <p class="text-xs text-white/75">
                        Played by {lastPlayedSeat?.username ?? `Seat #${gameState.trick.last_seat_id}`}
                        {#if gameState.trick.passed_seat_ids.length > 0}
                            · {gameState.trick.passed_seat_ids.length} passed
                        {/if}
                    </p>
                </div>
            </div>
        {:else}
            <div class="text-center">
                <p class="font-serif text-xl font-medium">Open Trick</p>
                <p class="mt-1 text-xs text-white/75">
                    {#if gameState.must_include_card}
                        Lead any legal combo containing {formatCard(gameState.must_include_card)}.
                    {:else}
                        Control holder may lead any Single, Pair, Triple, or 5-card combo.
                    {/if}
                </p>
            </div>
        {/if}

        {#if gameState.events.length > 0}
            <div class="flex flex-wrap items-center justify-center gap-x-3 gap-y-1 text-[11px] text-white/70">
                {#each gameState.events.slice(-3) as ev, idx (idx)}
                    <span>{seatName(ev.seat_id)}: {ev.label}</span>
                {/each}
            </div>
        {/if}
    </div>

    <!-- Private Player Hand & Controls OR Exited / Spectator notice -->
    {#if isSpectator || myHand === null}
        <div class="bg-muted/40 text-muted-foreground flex items-center justify-center gap-2 rounded-xl border border-dashed p-4 text-sm">
            <Eye class="size-4" aria-hidden="true" />
            Spectating public table state. Private hands stay hidden until the next Match.
        </div>
    {:else if myStanding}
        <div class="flex items-center justify-center gap-2 rounded-xl border border-amber-500/40 bg-amber-500/10 p-4 text-sm font-medium">
            <Crown class="size-4 text-amber-500" aria-hidden="true" />
            You finished {ordinal(myStanding.placement)}! Watching remaining Players finish…
        </div>
    {:else}
        <div class="bg-card flex flex-col gap-3 rounded-2xl border p-3 sm:p-4">
            {#if pageErrors.cards}
                <p class="text-destructive text-center text-sm font-medium" role="alert">
                    {pageErrors.cards}
                </p>
            {/if}
            {#if pageErrors.pass}
                <p class="text-destructive text-center text-sm font-medium" role="alert">
                    {pageErrors.pass}
                </p>
            {/if}

            <CardHand
                cards={myHand}
                bind:selectedKeys
                disabled={!isMyTurn || submitting}
                {mustIncludeKey}
            />

            <div class="flex flex-wrap items-center justify-center gap-2 border-t pt-3">
                <Button
                    onclick={playSelected}
                    disabled={!isMyTurn || selectedKeys.length === 0 || submitting}
                >
                    <Send class="size-4" aria-hidden="true" />
                    Play Selected ({selectedKeys.length})
                </Button>
                <Button
                    variant="secondary"
                    onclick={passTurn}
                    disabled={!isMyTurn || hasFreeControl || submitting}
                >
                    <SkipForward class="size-4" aria-hidden="true" />
                    Pass
                </Button>
                <Button
                    variant="ghost"
                    onclick={() => (selectedKeys = [])}
                    disabled={selectedKeys.length === 0 || submitting}
                >
                    <X class="size-4" aria-hidden="true" />
                    Clear
                </Button>
            </div>
        </div>
    {/if}
</div>
