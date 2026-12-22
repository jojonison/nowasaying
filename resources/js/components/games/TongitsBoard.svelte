<script lang="ts">
    import { page, router } from '@inertiajs/svelte';
    import {
        Crown,
        Eye,
        Layers,
        Plus,
        ShieldAlert,
        Sparkles,
        Trash2,
        X,
    } from '@lucide/svelte';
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
        RoomMembershipRole,
        TongitsPublicState,
        TongitsSeatPublic,
    } from '@/types';

    interface Props {
        roomCode: string;
        activeMatch: ActiveMatchView;
        gameState: TongitsPublicState;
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
        mySeatId !== null &&
            gameState.current_seat_id === mySeatId &&
            gameState.phase === 'playing',
    );
    const isDrawPhase = $derived(isMyTurn && gameState.turn_phase === 'draw');
    const isPlayPhase = $derived(isMyTurn && gameState.turn_phase === 'play');
    const canDrawStock = $derived(isDrawPhase && gameState.stock_count > 0 && !submitting);
    const canPickupDiscard = $derived(
        isDrawPhase && gameState.discard_pile_top !== null && selectedKeys.length >= 2 && !submitting,
    );
    const canExposeMeld = $derived(isPlayPhase && selectedKeys.length >= 3 && !submitting);
    const canSapaw = $derived(isPlayPhase && selectedKeys.length >= 1 && !submitting);
    const canDiscard = $derived(isPlayPhase && selectedKeys.length === 1 && !submitting);

    const currentTurnSeat = $derived(
        activeMatch.seats.find((s) => s.id === gameState.current_seat_id) ?? null,
    );
    const myPublicSeat = $derived(
        mySeatId !== null
            ? (gameState.seats.find((s) => s.seat_id === mySeatId) ?? null)
            : null,
    );
    const opponents = $derived(
        mySeatId === null
            ? activeMatch.seats
            : activeMatch.seats.filter((s) => s.id !== mySeatId),
    );
    const myHandKeys = $derived(new Set((myHand ?? []).map(cardKey)));

    $effect(() => {
        const filtered = selectedKeys.filter((k) => myHandKeys.has(k));
        if (filtered.length !== selectedKeys.length) {
            selectedKeys = filtered;
        }
    });

    $effect(() => {
        if (wasMyTurn === false && isMyTurn) {
            playTurnChime();
        }
        wasMyTurn = isMyTurn;
    });

    function publicSeat(seatId: number): TongitsSeatPublic | undefined {
        return gameState.seats.find((s) => s.seat_id === seatId);
    }

    function seatName(seatId: number): string {
        return activeMatch.seats.find((s) => s.id === seatId)?.username ?? `Seat #${seatId}`;
    }

    function isOnline(playerId: number): boolean {
        return onlineIds.includes(playerId);
    }

    function selectedCards(): { rank: string; suit: string }[] {
        if (!myHand) return [];
        return myHand
            .filter((c) => selectedKeys.includes(cardKey(c)))
            .map((c) => ({ rank: c.rank, suit: c.suit }));
    }

    function postAction(
        path: string,
        payload: Parameters<typeof router.post>[1],
        snap = false,
    ) {
        if (submitting) return;
        submitting = true;
        router.post(`/rooms/${roomCode}/matches/${activeMatch.id}/tongits/${path}`, payload, {
            preserveScroll: true,
            onSuccess: () => {
                selectedKeys = [];
                if (snap) playCardSnap();
            },
            onFinish: () => {
                submitting = false;
            },
        });
    }

    function drawFromStock() {
        if (!canDrawStock) return;
        postAction('draw-stock', {}, true);
    }

    function pickupDiscard() {
        if (!canPickupDiscard) return;
        postAction('pickup-discard', { handCards: selectedCards() }, true);
    }

    function exposeMeld() {
        if (!canExposeMeld) return;
        postAction('meld', { cards: selectedCards() }, true);
    }

    function sapawMeld(meldId: string) {
        if (!canSapaw) return;
        postAction('sapaw', { meldId, cards: selectedCards() }, true);
    }

    function discardSelected() {
        if (!canDiscard) return;
        const [card] = selectedCards();
        if (!card) return;
        postAction('discard', { card }, true);
    }

    const activeError = $derived(
        pageErrors.stock ?? pageErrors.meld ?? pageErrors.sapaw ?? pageErrors.card ?? null,
    );
</script>

<div class="flex flex-col gap-4">
    <!-- Opponents / public seats -->
    <div class="grid gap-2.5 sm:grid-cols-2">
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
                        {#if publicSeat(seat.id)?.is_dealer}
                            <Badge variant="secondary" class="h-5 gap-0.5 px-1.5 text-[10px]">
                                <Crown class="size-2.5 text-amber-500" aria-hidden="true" />
                                Dealer
                            </Badge>
                        {/if}
                        {#if seat.isCurrentTurn}
                            <Badge variant="default" class="h-5 px-1.5 text-[10px]">
                                {gameState.turn_phase === 'draw' ? 'Drawing' : 'Playing'}
                            </Badge>
                        {/if}
                        {#if publicSeat(seat.id)?.fight_blocked}
                            <Badge
                                variant="outline"
                                class="h-5 gap-0.5 border-amber-500/60 px-1.5 text-[10px] text-amber-700 dark:text-amber-400"
                            >
                                <ShieldAlert class="size-2.5" aria-hidden="true" />
                                Fight Blocked
                            </Badge>
                        {/if}
                        {#if seat.status === 'forfeited'}
                            <Badge variant="destructive" class="h-5 px-1.5 text-[10px]">Forfeited</Badge>
                        {/if}
                    </div>
                    <p class="text-muted-foreground mt-1 text-[11px]">
                        {publicSeat(seat.id)?.exposed_meld_count ?? 0} exposed meld{(publicSeat(seat.id)
                            ?.exposed_meld_count ?? 0) === 1
                            ? ''
                            : 's'}
                    </p>
                </div>
                <CardBack size="sm" count={publicSeat(seat.id)?.hand_count ?? 0} />
            </div>
        {/each}
    </div>

    <!-- Center felt table: Stock, Discard Pile & Exposed Melds -->
    <div
        class="bg-felt text-felt-foreground relative flex flex-col gap-5 rounded-2xl border border-emerald-900/40 px-4 py-5 shadow-inner"
    >
        <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
            <div class="flex flex-wrap items-center gap-2">
                {#if isMyTurn}
                    <Badge class="bg-amber-400 text-zinc-950 hover:bg-amber-400">
                        <Sparkles class="mr-1 size-3" aria-hidden="true" />
                        {isDrawPhase ? 'Your Turn · Draw or Pickup & Meld' : 'Your Turn · Meld, Sapaw, or Discard'}
                    </Badge>
                {:else if currentTurnSeat}
                    <Badge variant="secondary" class="bg-white/15 text-white hover:bg-white/15">
                        Waiting on {currentTurnSeat.username} ({gameState.turn_phase})
                    </Badge>
                {/if}
                {#if myPublicSeat?.fight_blocked}
                    <Badge class="bg-amber-600 text-white hover:bg-amber-600">
                        <ShieldAlert class="mr-1 size-3" aria-hidden="true" />
                        Fight Blocked (Sapaw-ed)
                    </Badge>
                {/if}
            </div>

            <span class="font-mono text-[11px] text-white/75">
                Turn {gameState.turn_count + (gameState.phase === 'playing' ? 1 : 0)} · Stock {gameState.stock_count}
            </span>
        </div>

        <!-- Stock & Discard Pile -->
        <div class="flex flex-wrap items-center justify-center gap-8 py-1">
            <button
                type="button"
                onclick={drawFromStock}
                disabled={!canDrawStock}
                class="group flex flex-col items-center gap-2 rounded-xl p-2 transition-transform focus-visible:outline-2 focus-visible:outline-amber-300 {canDrawStock
                    ? 'cursor-pointer ring-2 ring-amber-300/80 hover:-translate-y-0.5 hover:bg-white/10'
                    : 'cursor-default opacity-90'}"
            >
                <div class="relative">
                    <CardBack size="lg" count={gameState.stock_count} />
                </div>
                <span class="text-xs font-semibold tracking-wide uppercase">
                    Stock ({gameState.stock_count})
                </span>
            </button>

            <button
                type="button"
                onclick={pickupDiscard}
                disabled={!canPickupDiscard}
                class="group flex flex-col items-center gap-2 rounded-xl p-2 transition-transform focus-visible:outline-2 focus-visible:outline-amber-300 {canPickupDiscard
                    ? 'cursor-pointer ring-2 ring-emerald-300 hover:-translate-y-0.5 hover:bg-white/10'
                    : 'cursor-default'}"
            >
                {#if gameState.discard_pile_top}
                    <PlayingCard card={gameState.discard_pile_top} size="lg" />
                    <span class="text-xs font-semibold tracking-wide uppercase">
                        Discard ({formatCard(gameState.discard_pile_top)})
                    </span>
                {:else}
                    <div
                        class="flex h-[112px] w-[78px] items-center justify-center rounded-lg border-2 border-dashed border-white/30 text-[11px] text-white/60"
                    >
                        Empty
                    </div>
                    <span class="text-xs font-semibold tracking-wide uppercase">Discard Pile</span>
                {/if}
            </button>
        </div>

        <!-- Exposed Melds on table -->
        <div class="flex flex-col gap-2">
            <div class="flex items-center justify-between text-xs text-white/80">
                <span class="font-semibold tracking-wide uppercase">
                    Exposed Melds ({gameState.exposed_melds.length})
                </span>
                {#if canSapaw}
                    <span class="font-medium text-amber-300">Click any meld to Sapaw selected card(s)</span>
                {/if}
            </div>

            {#if gameState.exposed_melds.length === 0}
                <p class="rounded-xl border border-dashed border-white/25 px-3 py-3 text-center text-xs text-white/65">
                    No exposed Melds yet.
                </p>
            {:else}
                <div class="flex flex-wrap gap-2.5">
                    {#each gameState.exposed_melds as meld (meld.id)}
                        <button
                            type="button"
                            onclick={() => sapawMeld(meld.id)}
                            disabled={!canSapaw}
                            class="flex flex-col gap-1.5 rounded-xl border bg-black/20 p-2.5 text-left transition-all {canSapaw
                                ? 'cursor-pointer border-amber-300/80 hover:-translate-y-0.5 hover:bg-white/15'
                                : 'cursor-default border-white/15'}"
                        >
                            <div class="flex items-center justify-between gap-2 text-[11px]">
                                <span class="font-semibold text-white">
                                    {seatName(meld.owner_seat_id)}
                                </span>
                                <Badge variant="secondary" class="h-4 px-1.5 text-[10px] uppercase">
                                    {meld.kind}
                                </Badge>
                            </div>
                            <div class="flex flex-wrap gap-1">
                                {#each meld.cards as card (cardKey(card))}
                                    <PlayingCard {card} size="sm" />
                                {/each}
                            </div>
                        </button>
                    {/each}
                </div>
            {/if}
        </div>

        {#if gameState.events.length > 0}
            <div class="flex flex-wrap items-center justify-center gap-x-3 gap-y-1 text-[11px] text-white/70">
                {#each gameState.events.slice(-3) as ev, idx (idx)}
                    <span>{seatName(ev.seat_id)}: {ev.label}</span>
                {/each}
            </div>
        {/if}
    </div>

    <!-- Private Player Hand & Controls OR Spectator notice -->
    {#if isSpectator || myHand === null}
        <div
            class="bg-muted/40 text-muted-foreground flex items-center justify-center gap-2 rounded-xl border border-dashed p-4 text-sm"
        >
            <Eye class="size-4" aria-hidden="true" />
            Spectating public table state. Private hands and Stock order stay hidden until the next Match.
        </div>
    {:else}
        <div class="bg-card flex flex-col gap-3 rounded-2xl border p-3 sm:p-4">
            {#if myPublicSeat?.is_dealer}
                <div class="flex items-center justify-center gap-1.5 text-xs font-medium text-amber-700 dark:text-amber-400">
                    <Crown class="size-3.5" aria-hidden="true" />
                    You are the Dealer this Match
                </div>
            {/if}

            {#if activeError}
                <p class="text-destructive text-center text-sm font-medium" role="alert">
                    {activeError}
                </p>
            {/if}

            <CardHand
                cards={myHand}
                bind:selectedKeys
                disabled={!isMyTurn || submitting}
                maxSelectable={13}
            />

            <div class="flex flex-wrap items-center justify-center gap-2 border-t pt-3">
                {#if isDrawPhase}
                    <Button onclick={drawFromStock} disabled={!canDrawStock}>
                        <Plus class="size-4" aria-hidden="true" />
                        Draw Stock
                    </Button>
                    <Button variant="secondary" onclick={pickupDiscard} disabled={!canPickupDiscard}>
                        <Layers class="size-4" aria-hidden="true" />
                        Pickup & Meld ({selectedKeys.length})
                    </Button>
                {:else}
                    <Button onclick={exposeMeld} disabled={!canExposeMeld}>
                        <Layers class="size-4" aria-hidden="true" />
                        Expose Meld ({selectedKeys.length})
                    </Button>
                    <Button variant="secondary" onclick={discardSelected} disabled={!canDiscard}>
                        <Trash2 class="size-4" aria-hidden="true" />
                        Discard
                    </Button>
                {/if}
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
