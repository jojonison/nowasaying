<script lang="ts">
    import { router } from '@inertiajs/svelte';
    import { Check, Clock, Lock, Sparkles, Trophy, X } from '@lucide/svelte';
    import { Badge } from '@/components/ui/badge';
    import { Button } from '@/components/ui/button';
    import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
    import { Input } from '@/components/ui/input';
    import { playBuzzer, playCountdownTick } from '@/lib/audio';
    import {
        adjustedServerNowMs,
        computeClockOffsetMs,
        nextSyncRetryAfterMs,
        shouldTriggerSync,
    } from '@/lib/wordyTimer';
    import type {
        SeatView,
        WordyInvalidReason,
        WordyMySubmission,
        WordyPublicState,
    } from '@/types';

    interface Props {
        roomCode: string;
        matchId: number;
        state: WordyPublicState;
        seats: SeatView[];
        myPlayerId: number | null;
        mySeatId: number | null;
        mySubmission: WordyMySubmission | null;
        isSpectator: boolean;
        serverNowMs?: number | null;
        onBackToRoom?: () => void;
    }

    let {
        roomCode,
        matchId,
        state: wordy,
        seats,
        myPlayerId,
        mySeatId,
        mySubmission,
        isSpectator,
        serverNowMs = null,
        onBackToRoom,
    }: Props = $props();

    let draft = $state('');
    let isLocked = $state(false);
    let saving = $state(false);
    let saveError = $state<string | null>(null);
    let readying = $state(false);
    let nowMs = $state(Date.now());
    let clockOffsetMs = $state(0);
    let lastTickSecond = $state<number | null>(null);
    let lastRevealedRound = $state<number | null>(null);
    let syncInFlight = $state(false);
    let syncRetryAfterMs = $state(0);
    let autoSubmittedRound = $state<number | null>(null);
    let debounceTimer: ReturnType<typeof setTimeout> | null = null;
    let lastSeededRound = $state<number>(0);

    const isActiveSeatedPlayer = $derived(
        !isSpectator &&
            mySeatId !== null &&
            myPlayerId !== null &&
            wordy.activePlayerIds.includes(myPlayerId),
    );

    const isReady = $derived(myPlayerId !== null && wordy.readyPlayerIds.includes(myPlayerId));
    const effectiveNowMs = $derived(adjustedServerNowMs(nowMs, clockOffsetMs));

    const remainingRoundMs = $derived(Math.max(0, wordy.roundEndsAtMs - effectiveNowMs));
    const remainingRoundSec = $derived(Math.ceil(remainingRoundMs / 1000));
    const remainingNextMs = $derived(
        wordy.nextRoundAtMs !== null ? Math.max(0, wordy.nextRoundAtMs - effectiveNowMs) : 0,
    );
    const remainingNextSec = $derived(Math.ceil(remainingNextMs / 1000));

    function xsrfToken(): string {
        if (typeof document === 'undefined') return '';
        const match = document.cookie.match(/(?:^|;\s*)XSRF-TOKEN=([^;]+)/);
        return match ? decodeURIComponent(match[1]) : '';
    }

    function usernameFor(playerId: number): string {
        return seats.find((s) => s.playerId === playerId)?.username ?? `Player #${playerId}`;
    }

    function scoreFor(playerId: number): number {
        return wordy.scores[String(playerId)] ?? 0;
    }

    function invalidReasonLabel(reason: WordyInvalidReason | null): string {
        switch (reason) {
            case 'empty':
                return 'No word';
            case 'invalid_characters':
                return 'Letters only';
            case 'too_short':
                return 'Too short (min 2)';
            case 'not_in_rack':
                return 'Not in Rack';
            case 'not_in_wordlist':
                return 'Not in Wordlist';
            default:
                return 'Invalid';
        }
    }

    const tileStates = $derived.by(() => {
        const remainingCounts = new Map<string, number>();
        for (const ch of draft.trim().toUpperCase()) {
            if (ch >= 'A' && ch <= 'Z') {
                remainingCounts.set(ch, (remainingCounts.get(ch) ?? 0) + 1);
            }
        }
        return wordy.rack.map((letter) => {
            const upper = letter.toUpperCase();
            const count = remainingCounts.get(upper) ?? 0;
            if (count > 0) {
                remainingCounts.set(upper, count - 1);
                return { letter: upper, used: true };
            }
            return { letter: upper, used: false };
        });
    });

    const extraLetters = $derived.by(() => {
        const available = new Map<string, number>();
        for (const ch of wordy.rack) {
            const upper = ch.toUpperCase();
            available.set(upper, (available.get(upper) ?? 0) + 1);
        }
        const extras: string[] = [];
        for (const ch of draft.trim().toUpperCase()) {
            if (ch < 'A' || ch > 'Z') {
                extras.push(ch);
                continue;
            }
            const count = available.get(ch) ?? 0;
            if (count > 0) {
                available.set(ch, count - 1);
            } else {
                extras.push(ch);
            }
        }
        return extras;
    });

    const sortedSeats = $derived.by(() => {
        return [...seats].sort((a, b) => {
            const scoreDiff = scoreFor(b.playerId) - scoreFor(a.playerId);
            if (scoreDiff !== 0) return scoreDiff;
            return a.seatOrder - b.seatOrder;
        });
    });

    // Seed input from server submission on round changes or reload.
    $effect(() => {
        if (wordy.phase === 'playing' && wordy.roundNumber !== lastSeededRound) {
            lastSeededRound = wordy.roundNumber;
            draft = mySubmission?.word ?? '';
            isLocked = mySubmission?.locked ?? false;
            saveError = null;
            lastTickSecond = null;
        }
        if (wordy.phase === 'playing' && mySubmission?.locked && !isLocked) {
            draft = mySubmission.word;
            isLocked = true;
        }
    });

    // Play buzzer once when a round transitions to revealed/completed.
    $effect(() => {
        if (
            (wordy.phase === 'between_rounds' || wordy.phase === 'completed') &&
            wordy.lastRound &&
            lastRevealedRound !== wordy.lastRound.roundNumber
        ) {
            if (lastRevealedRound !== null || lastSeededRound === wordy.lastRound.roundNumber) {
                playBuzzer();
            }
            lastRevealedRound = wordy.lastRound.roundNumber;
        }
    });

    // Align local timer with host server clock whenever fresh props arrive.
    $effect(() => {
        if (typeof serverNowMs === 'number') {
            clockOffsetMs = computeClockOffsetMs(serverNowMs, Date.now());
        }
    });

    // Reset sync backoff when round or phase transitions.
    $effect(() => {
        void wordy.phase;
        void wordy.roundNumber;
        syncRetryAfterMs = 0;
    });

    // Server-authoritative timer tick + Web Audio cues + auto-submit / sync triggers.
    $effect(() => {
        if (wordy.phase === 'completed') return;

        const interval = setInterval(() => {
            const clientNow = Date.now();
            nowMs = clientNow;
            const serverNow = adjustedServerNowMs(clientNow, clockOffsetMs);

            if (wordy.phase === 'playing') {
                const sec = Math.ceil(Math.max(0, wordy.roundEndsAtMs - serverNow) / 1000);
                if (sec > 0 && sec <= 5 && sec !== lastTickSecond) {
                    lastTickSecond = sec;
                    playCountdownTick(sec <= 3);
                }

                if (
                    serverNow >= wordy.roundEndsAtMs &&
                    isActiveSeatedPlayer &&
                    !isLocked &&
                    autoSubmittedRound !== wordy.roundNumber
                ) {
                    autoSubmittedRound = wordy.roundNumber;
                    void sendSubmission(draft, false);
                }

                const targetMs = wordy.graceEndsAtMs + 150;
                if (
                    shouldTriggerSync({
                        effectiveNowMs: serverNow,
                        targetMs,
                        clientNowMs: clientNow,
                        retryAfterMs: syncRetryAfterMs,
                        inFlight: syncInFlight,
                    })
                ) {
                    void triggerSync(targetMs);
                }
            } else if (wordy.phase === 'between_rounds' && wordy.nextRoundAtMs !== null) {
                const targetMs = wordy.nextRoundAtMs + 100;
                if (
                    shouldTriggerSync({
                        effectiveNowMs: serverNow,
                        targetMs,
                        clientNowMs: clientNow,
                        retryAfterMs: syncRetryAfterMs,
                        inFlight: syncInFlight,
                    })
                ) {
                    void triggerSync(targetMs);
                }
            }
        }, 120);

        return () => clearInterval(interval);
    });

    $effect(() => {
        return () => {
            if (debounceTimer) clearTimeout(debounceTimer);
        };
    });

    async function sendSubmission(word: string, lock: boolean) {
        if (!isActiveSeatedPlayer || wordy.phase !== 'playing') return;
        saving = true;
        saveError = null;
        try {
            const res = await fetch(`/rooms/${roomCode}/matches/${matchId}/wordy/submission`, {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    'X-XSRF-TOKEN': xsrfToken(),
                },
                body: JSON.stringify({ word, lock }),
            });
            if (!res.ok) {
                saveError = 'Could not save your Submission.';
                return;
            }
            const data = (await res.json()) as {
                outcome: string;
                phase: string;
                mySubmission: WordyMySubmission | null;
            };
            if (data.mySubmission) {
                isLocked = data.mySubmission.locked;
                if (lock) {
                    draft = data.mySubmission.word;
                }
            }
            if (data.phase !== 'playing') {
                reloadRoom();
            }
        } catch {
            saveError = 'Network issue — will retry before timer ends.';
        } finally {
            saving = false;
        }
    }

    function handleInput() {
        if (isLocked || !isActiveSeatedPlayer || wordy.phase !== 'playing') return;
        if (debounceTimer) clearTimeout(debounceTimer);
        const current = draft;
        debounceTimer = setTimeout(() => {
            void sendSubmission(current, false);
        }, 180);
    }

    function handleLockSubmit(event: SubmitEvent) {
        event.preventDefault();
        if (isLocked || !isActiveSeatedPlayer || wordy.phase !== 'playing') return;
        if (debounceTimer) {
            clearTimeout(debounceTimer);
            debounceTimer = null;
        }
        void sendSubmission(draft, true);
    }

    async function markReady() {
        if (!isActiveSeatedPlayer || isReady || readying) return;
        readying = true;
        try {
            const res = await fetch(`/rooms/${roomCode}/matches/${matchId}/wordy/ready`, {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    'X-XSRF-TOKEN': xsrfToken(),
                },
                body: JSON.stringify({}),
            });
            if (res.ok) {
                reloadRoom();
            }
        } finally {
            readying = false;
        }
    }

    async function triggerSync(targetMs: number) {
        if (syncInFlight) return;
        syncInFlight = true;
        try {
            const res = await fetch(`/rooms/${roomCode}/matches/${matchId}/wordy/sync`, {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    'X-XSRF-TOKEN': xsrfToken(),
                },
                body: JSON.stringify({}),
            });
            if (res.ok) {
                const data = (await res.json()) as {
                    changed?: boolean;
                    serverNowMs?: number;
                };
                const receivedAtMs = Date.now();
                if (typeof data.serverNowMs === 'number') {
                    clockOffsetMs = computeClockOffsetMs(data.serverNowMs, receivedAtMs);
                }
                if (data.changed) {
                    syncRetryAfterMs = 0;
                    reloadRoom();
                } else {
                    const effectiveServerNow =
                        typeof data.serverNowMs === 'number'
                            ? data.serverNowMs
                            : adjustedServerNowMs(receivedAtMs, clockOffsetMs);
                    syncRetryAfterMs = nextSyncRetryAfterMs(
                        receivedAtMs,
                        targetMs,
                        effectiveServerNow,
                    );
                }
            } else {
                syncRetryAfterMs = Date.now() + 400;
            }
        } catch {
            syncRetryAfterMs = Date.now() + 400;
        } finally {
            syncInFlight = false;
        }
    }

    function reloadRoom() {
        router.reload({
            only: [
                'room',
                'isHost',
                'myRole',
                'mySeatId',
                'wordyState',
                'myWordySubmission',
                'completedWordyMatch',
                'serverNowMs',
            ],
        });
    }
</script>

<div class="flex flex-col gap-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex flex-wrap items-center gap-2">
            <Badge variant="default" class="font-mono">Round {wordy.roundNumber}</Badge>
            <Badge variant="outline">First to {wordy.settings.target_wins}</Badge>
            <Badge variant="secondary">{wordy.rack.length} tiles</Badge>
        </div>

        {#if wordy.phase === 'playing'}
            <div
                class="inline-flex items-center gap-2 rounded-full border px-3.5 py-1.5 font-mono text-lg font-semibold {remainingRoundSec <= 3
                    ? 'border-destructive bg-destructive/10 text-destructive animate-pulse'
                    : 'border-border bg-muted/60'}"
            >
                <Clock class="size-4" aria-hidden="true" />
                <span>{remainingRoundSec}s</span>
            </div>
        {:else if wordy.phase === 'between_rounds'}
            <div class="inline-flex items-center gap-2 rounded-full border px-3 py-1 font-mono text-sm">
                <Clock class="size-3.5" aria-hidden="true" />
                <span>Next round in {remainingNextSec}s</span>
            </div>
        {:else}
            <Badge variant="default" class="gap-1">
                <Trophy class="size-3.5" aria-hidden="true" />
                Match Complete
            </Badge>
        {/if}
    </div>

    {#if wordy.phase === 'playing'}
        <Card class="bg-felt/5 border-felt/25">
            <CardHeader class="pb-3">
                <CardTitle class="text-base">Rack</CardTitle>
                <CardDescription>
                    Use each letter once. Shortest valid Submission is 2 letters.
                </CardDescription>
            </CardHeader>
            <CardContent class="flex flex-col gap-4">
                <div class="flex flex-wrap justify-center gap-2 py-2" aria-label="Wordy Rack">
                    {#each tileStates as tile, i (i)}
                        <span
                            class="flex size-11 items-center justify-center rounded-lg border text-lg font-bold tracking-wide shadow-xs transition-all sm:size-12 sm:text-xl {tile.used
                                ? 'border-primary/40 bg-primary/15 text-primary scale-95 opacity-60'
                                : 'border-amber-900/20 bg-amber-50 text-zinc-900'}"
                        >
                            {tile.letter}
                        </span>
                    {/each}
                </div>

                {#if isActiveSeatedPlayer}
                    <form onsubmit={handleLockSubmit} class="flex flex-col gap-2">
                        <div class="flex flex-col gap-2 sm:flex-row">
                            <Input
                                type="text"
                                bind:value={draft}
                                oninput={handleInput}
                                disabled={isLocked}
                                autocomplete="off"
                                autocapitalize="off"
                                spellcheck={false}
                                placeholder={isLocked ? 'Submission locked in!' : 'Type your best word...'}
                                class="h-12 font-mono text-lg tracking-wider uppercase"
                                autofocus
                            />
                            <Button type="submit" size="lg" disabled={isLocked || saving} class="sm:min-w-36">
                                {#if isLocked}
                                    <Lock class="size-4" aria-hidden="true" />
                                    Locked In
                                {:else}
                                    Lock In
                                {/if}
                            </Button>
                        </div>

                        <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
                            <div class="flex items-center gap-2">
                                {#if isLocked}
                                    <span class="font-medium text-emerald-700 dark:text-emerald-400">
                                        Waiting for other Players to finish...
                                    </span>
                                {:else if extraLetters.length > 0}
                                    <span class="text-destructive font-medium">
                                        Not in Rack: {extraLetters.join(', ')}
                                    </span>
                                {:else if draft.trim().length === 1}
                                    <span class="text-amber-700 dark:text-amber-400">
                                        Needs at least 2 letters.
                                    </span>
                                {:else}
                                    <span class="text-muted-foreground">
                                        Auto-saves as you type · Press Enter to lock in early.
                                    </span>
                                {/if}
                            </div>
                            <span class="text-muted-foreground">
                                {wordy.lockedPlayerIds.length}/{wordy.activePlayerIds.length} locked
                            </span>
                        </div>
                        {#if saveError}
                            <p class="text-destructive text-xs" role="alert">{saveError}</p>
                        {/if}
                    </form>
                {:else}
                    <div class="bg-muted/50 rounded-lg p-3 text-center text-sm">
                        <p class="font-medium">
                            {isSpectator
                                ? 'Spectating round — Submissions stay hidden until reveal.'
                                : 'Your Seat is forfeited for this Match.'}
                        </p>
                        <p class="text-muted-foreground mt-0.5 text-xs">
                            {wordy.submittedCount} entered · {wordy.lockedPlayerIds.length}/{wordy.activePlayerIds.length} locked in
                        </p>
                    </div>
                {/if}
            </CardContent>
        </Card>
    {:else if wordy.phase === 'completed' || wordy.lastRound}
        <Card
            class={wordy.phase === 'completed'
                ? 'border-amber-500/40 bg-amber-50/40 dark:bg-amber-950/20'
                : wordy.lastRound?.isTied
                  ? 'border-muted-foreground/30'
                  : 'border-emerald-500/40 bg-emerald-50/30 dark:bg-emerald-950/20'}
        >
            <CardHeader>
                {#if wordy.phase === 'completed'}
                    <CardTitle class="flex items-center gap-2 font-serif text-2xl">
                        <Trophy class="size-6 text-amber-500" aria-hidden="true" />
                        {wordy.winnerPlayerId !== null
                            ? `${usernameFor(wordy.winnerPlayerId)} wins the Match!`
                            : 'Match Complete'}
                    </CardTitle>
                    <CardDescription>
                        Final standings recorded. Ready to play another round back in the Room.
                    </CardDescription>
                {:else if wordy.lastRound?.isTied}
                    <CardTitle class="flex items-center gap-2 font-serif text-2xl">
                        Tied Round — No Point Awarded
                    </CardTitle>
                    <CardDescription>
                        {wordy.lastRound.tieReason === 'no_valid_words'
                            ? 'No valid Submissions this round.'
                            : 'Multiple Players tied for the longest valid Submission.'}
                    </CardDescription>
                {:else if wordy.lastRound}
                    <CardTitle class="flex items-center gap-2 font-serif text-2xl">
                        <Sparkles class="size-5 text-emerald-600" aria-hidden="true" />
                        {wordy.lastRound.winnerPlayerId !== null
                            ? `${usernameFor(wordy.lastRound.winnerPlayerId)} wins Round ${wordy.lastRound.roundNumber}!`
                            : `Round ${wordy.lastRound.roundNumber} Complete`}
                    </CardTitle>
                    <CardDescription>
                        Winning word:
                        <span class="font-mono font-semibold uppercase">
                            {wordy.lastRound.winningWord}
                        </span>
                        ({wordy.lastRound.winningWord?.length ?? 0} letters)
                    </CardDescription>
                {/if}
            </CardHeader>

            <CardContent class="flex flex-col gap-4">
                {#if wordy.lastRound}
                    <div class="flex flex-wrap gap-1.5" aria-label="Round Rack">
                        {#each wordy.lastRound.rack as letter, i (i)}
                            <span
                                class="bg-muted inline-flex size-7 items-center justify-center rounded border font-mono text-xs font-semibold uppercase"
                            >
                                {letter}
                            </span>
                        {/each}
                    </div>

                    <ul class="flex flex-col gap-2">
                        {#each wordy.lastRound.results as entry (entry.playerId)}
                            <li
                                class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2 text-sm {entry.isWinner
                                    ? 'border-emerald-500/50 bg-emerald-500/10'
                                    : 'bg-background'}"
                            >
                                <div class="flex items-center gap-2">
                                    <span class="font-medium">{usernameFor(entry.playerId)}</span>
                                    <span class="font-mono text-base font-semibold uppercase">
                                        {entry.word || '—'}
                                    </span>
                                    {#if entry.isValid}
                                        <span class="text-muted-foreground text-xs">({entry.length})</span>
                                    {/if}
                                </div>

                                <div class="flex items-center gap-2">
                                    {#if entry.isWinner}
                                        <Badge variant="default" class="gap-1">
                                            <Check class="size-3" aria-hidden="true" />
                                            +1 Win
                                        </Badge>
                                    {:else if entry.isValid}
                                        <Badge variant="secondary" class="gap-1">
                                            <Check class="size-3" aria-hidden="true" />
                                            Valid
                                        </Badge>
                                    {:else}
                                        <Badge variant="destructive" class="gap-1">
                                            <X class="size-3" aria-hidden="true" />
                                            {invalidReasonLabel(entry.invalidReason)}
                                        </Badge>
                                    {/if}
                                </div>
                            </li>
                        {/each}
                    </ul>
                {/if}

                {#if wordy.phase === 'between_rounds' && isActiveSeatedPlayer}
                    <div class="flex flex-wrap items-center justify-between gap-3 pt-1">
                        <span class="text-muted-foreground text-xs">
                            {wordy.readyPlayerIds.length}/{wordy.activePlayerIds.length} ready · Auto-starts in {remainingNextSec}s
                        </span>
                        <Button onclick={markReady} disabled={isReady || readying}>
                            {#if isReady}
                                <Check class="size-4" aria-hidden="true" />
                                Ready
                            {:else}
                                Ready for Next Round
                            {/if}
                        </Button>
                    </div>
                {:else if wordy.phase === 'completed'}
                    <div class="flex flex-col gap-3 pt-2">
                        <h3 class="text-sm font-medium">Final Standings</h3>
                        <ul class="flex flex-col gap-1.5">
                            {#each wordy.standings as standing (standing.playerId)}
                                <li
                                    class="flex items-center justify-between rounded-lg border px-3 py-2 text-sm {standing.outcome === 'won'
                                        ? 'border-amber-500/50 bg-amber-500/10'
                                        : 'bg-background'}"
                                >
                                    <div class="flex items-center gap-2">
                                        <span class="text-muted-foreground font-mono text-xs">
                                            #{standing.placement}
                                        </span>
                                        <span class="font-medium">{usernameFor(standing.playerId)}</span>
                                        {#if standing.isForfeited}
                                            <Badge variant="destructive">Forfeited</Badge>
                                        {/if}
                                    </div>
                                    <span class="font-mono font-semibold">
                                        {standing.score} / {wordy.settings.target_wins}
                                    </span>
                                </li>
                            {/each}
                        </ul>

                        {#if onBackToRoom}
                            <div class="flex justify-end pt-1">
                                <Button onclick={onBackToRoom}>Back to Room</Button>
                            </div>
                        {/if}
                    </div>
                {/if}
            </CardContent>
        </Card>
    {/if}

    {#if wordy.phase !== 'completed'}
        <div class="flex flex-wrap gap-2">
            {#each sortedSeats as seat (seat.id)}
                <div
                    class="flex items-center gap-2 rounded-lg border px-3 py-1.5 text-sm {seat.status === 'forfeited'
                        ? 'opacity-50'
                        : ''}"
                >
                    <span class="font-medium">{seat.username}</span>
                    <span class="font-mono text-xs font-semibold">
                        {scoreFor(seat.playerId)}/{wordy.settings.target_wins}
                    </span>
                    {#if wordy.phase === 'playing' && wordy.lockedPlayerIds.includes(seat.playerId)}
                        <Lock class="size-3.5 text-emerald-600" aria-label="Locked in" />
                    {/if}
                    {#if wordy.phase === 'between_rounds' && wordy.readyPlayerIds.includes(seat.playerId)}
                        <Check class="size-3.5 text-emerald-600" aria-label="Ready" />
                    {/if}
                </div>
            {/each}
        </div>
    {/if}
</div>
