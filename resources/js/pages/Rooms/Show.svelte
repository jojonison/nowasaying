<script lang="ts">
    import { Link, page, router } from '@inertiajs/svelte';
    import { echo, echoIsConfigured } from '@laravel/echo-svelte';
    import {
        ArrowLeft,
        Ban,
        Check,
        Copy,
        Crown,
        Eye,
        LogOut,
        Play,
        QrCode,
        Settings2,
        SkipForward,
        Square,
        UserMinus,
        Users,
    } from '@lucide/svelte';
    import { formatCard, cardKey, PlayingCard } from '@/components/cards';
    import PusoyDosBoard from '@/components/games/PusoyDosBoard.svelte';
    import TongitsBoard from '@/components/games/TongitsBoard.svelte';
    import RoomChat from '@/components/room/RoomChat.svelte';
    import { Badge } from '@/components/ui/badge';
    import { Button, buttonVariants } from '@/components/ui/button';
    import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
    import { Input } from '@/components/ui/input';
    import { Label } from '@/components/ui/label';
    import { Separator } from '@/components/ui/separator';
    import WordyBoard from '@/components/games/WordyBoard.svelte';
    import AppLayout from '@/layouts/AppLayout.svelte';
    import type { PlayingCardData } from '@/components/cards';
    import type {
        AuthProps,
        GameKind,
        PusoyDosPublicState,
        RoomMembershipRole,
        RoomMessageSummary,
        RoomSettings,
        RoomView,
        SeatView,
        TongitsPublicState,
        TongitsSecretMeld,
        WordyMySubmission,
        WordyPublicState,
    } from '@/types';

    interface CompletedStandingView {
        seatId: number;
        playerId: number;
        username: string;
        placement: number;
        outcome: string;
        cardsRemaining: number;
        highestCard: PlayingCardData | null;
    }

    interface CompletedPusoyDosView {
        matchId: number;
        winnerPlayerId: number | null;
        standings: CompletedStandingView[];
        endedAt: string | null;
    }

    interface CompletedWordyMatchView {
        id: number;
        state: WordyPublicState;
        seats: SeatView[];
    }

    interface CompletedTongitsStandingView {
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

    interface CompletedTongitsView {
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

    interface PresenceMember {
        id: number;
        username: string;
        role: RoomMembershipRole;
    }

    interface Props {
        room: RoomView;
        qrSvg: string;
        roomUrl: string;
        isHost: boolean;
        myRole: RoomMembershipRole;
        mySeatId: number | null;
        messages: RoomMessageSummary[];
        pusoyDosState?: PusoyDosPublicState | null;
        myPusoyDosHand?: PlayingCardData[] | null;
        lastCompletedPusoyDos?: CompletedPusoyDosView | null;
        tongitsState?: TongitsPublicState | null;
        myTongitsHand?: PlayingCardData[] | null;
        lastCompletedTongits?: CompletedTongitsView | null;
        wordyState?: WordyPublicState | null;
        myWordySubmission?: WordyMySubmission | null;
        completedWordyMatch?: CompletedWordyMatchView | null;
        serverNowMs?: number | null;
    }

    let {
        room,
        qrSvg,
        roomUrl,
        isHost,
        myRole,
        mySeatId,
        messages: initialMessages,
        pusoyDosState = null,
        myPusoyDosHand = null,
        lastCompletedPusoyDos = null,
        tongitsState = null,
        myTongitsHand = null,
        lastCompletedTongits = null,
        wordyState = null,
        myWordySubmission = null,
        completedWordyMatch = null,
        serverNowMs = null,
    }: Props = $props();

    let dismissedCompletedMatchId = $state<number | null>(null);
    const authPlayer = $derived((page.props.auth as AuthProps | undefined)?.player ?? null);

    let copied = $state<'code' | 'url' | null>(null);
    let onlineIds = $state<number[]>([]);
    let realtimeStatus = $state<'connecting' | 'live' | 'offline'>('offline');
    let savingSettings = $state(false);
    let settingsSaved = $state(false);
    let launching = $state(false);
    let chatMessages = $state<RoomMessageSummary[]>([]);
    let seededRoomCode: string | null = null;

    let selectedGame = $state<GameKind>('wordy');
    let settingsDraft = $state<RoomSettings>({
        wordy: { rack_size: 17, round_seconds: 10, target_wins: 3 },
        pusoy_dos: {
            flush_tiebreak: 'rank_first',
            straight_order: 'ace_high',
            bombs_enabled: false,
            end_mode: 'first_out',
        },
        tongits: { jackpot_mode: false },
    });

    const pageErrors = $derived((page.props.errors as Record<string, string> | undefined) ?? {});
    const currentPlayerId = $derived(
        ((page.props.auth as AuthProps | undefined)?.player?.id) ?? null,
    );

    function mergeMessage(incoming: RoomMessageSummary) {
        if (chatMessages.some((msg) => msg.id === incoming.id)) {
            return;
        }
        chatMessages = [...chatMessages, incoming].sort((a, b) => a.id - b.id);
    }

    const gameOptions: { id: GameKind; label: string; range: string; minPlayers: number }[] = [
        { id: 'wordy', label: 'Wordy', range: '2–12 Players', minPlayers: 2 },
        { id: 'pusoy_dos', label: 'Pusoy Dos', range: '2–10 Players', minPlayers: 2 },
        { id: 'tongits', label: 'Tongits', range: '2–3 Players', minPlayers: 2 },
    ];

    $effect(() => {
        selectedGame = room.selectedGame;
        settingsDraft = {
            wordy: { ...room.settings.wordy },
            pusoy_dos: { ...room.settings.pusoy_dos },
            tongits: { ...room.settings.tongits },
        };
    });

    $effect(() => {
        if (seededRoomCode !== room.code) {
            seededRoomCode = room.code;
            chatMessages = [...initialMessages];
        }
    });

    $effect(() => {
        if (typeof window === 'undefined' || !echoIsConfigured()) {
            realtimeStatus = 'offline';
            return;
        }

        const channelName = `rooms.${room.code}`;
        realtimeStatus = 'connecting';

        const channel = echo().join(channelName);
        const reloadRoom = () => {
            router.reload({
                only: [
                    'room',
                    'isHost',
                    'myRole',
                    'mySeatId',
                    'pusoyDosState',
                    'myPusoyDosHand',
                    'lastCompletedPusoyDos',
                    'tongitsState',
                    'myTongitsHand',
                    'lastCompletedTongits',
                    'wordyState',
                    'myWordySubmission',
                    'completedWordyMatch',
                    'serverNowMs',
                ],
            });
        };

        channel
            .here((members: PresenceMember[]) => {
                realtimeStatus = 'live';
                onlineIds = members.map((m) => m.id);
            })
            .joining((member: PresenceMember) => {
                if (!onlineIds.includes(member.id)) {
                    onlineIds = [...onlineIds, member.id];
                }
            })
            .leaving((member: PresenceMember) => {
                onlineIds = onlineIds.filter((id) => id !== member.id);
            })
            .listen('RoomUpdated', reloadRoom)
            .listen('MatchUpdated', reloadRoom)
            .listen('WordyUpdated', reloadRoom)
            .listen(
                'RoomMessageSent',
                (event: { code?: string; message?: RoomMessageSummary }) => {
                    if (event?.message) {
                        mergeMessage(event.message);
                    }
                },
            );

        return () => {
            echo().leave(channelName);
        };
    });

    function isOnline(playerId: number): boolean {
        return onlineIds.includes(playerId);
    }

    function isSeatFinished(seatId: number): boolean {
        return Boolean(pusoyDosState?.finished_seat_ids.includes(seatId));
    }

    async function copyText(value: string, kind: 'code' | 'url') {
        try {
            await navigator.clipboard.writeText(value);
            copied = kind;
            setTimeout(() => {
                if (copied === kind) copied = null;
            }, 1600);
        } catch {
            // Clipboard unavailable on insecure LAN origins in some browsers.
        }
    }

    function saveSettings() {
        savingSettings = true;
        settingsSaved = false;
        router.patch(
            `/rooms/${room.code}/settings`,
            {
                selected_game: selectedGame,
                settings: {
                    wordy: { ...settingsDraft.wordy },
                    pusoy_dos: { ...settingsDraft.pusoy_dos },
                    tongits: { ...settingsDraft.tongits },
                },
            },
            {
                preserveScroll: true,
                onSuccess: () => {
                    settingsSaved = true;
                    setTimeout(() => {
                        settingsSaved = false;
                    }, 1800);
                },
                onFinish: () => {
                    savingSettings = false;
                },
            },
        );
    }

    function launchMatch() {
        launching = true;
        router.post(
            `/rooms/${room.code}/matches`,
            {
                selected_game: selectedGame,
                settings: {
                    wordy: { ...settingsDraft.wordy },
                    pusoy_dos: { ...settingsDraft.pusoy_dos },
                    tongits: { ...settingsDraft.tongits },
                },
            },
            {
                preserveScroll: true,
                onFinish: () => {
                    launching = false;
                },
            },
        );
    }

    function skipSeat(seatId: number) {
        router.post(`/rooms/${room.code}/seats/${seatId}/skip`, {}, { preserveScroll: true });
    }

    function forfeitSeat(seatId: number, kick: boolean) {
        router.post(`/rooms/${room.code}/seats/${seatId}/forfeit`, { kick }, { preserveScroll: true });
    }

    function abortMatch(matchId: number) {
        router.post(`/rooms/${room.code}/matches/${matchId}/abort`, {}, { preserveScroll: true });
    }

    const activeMatch = $derived(room.activeMatch);
    const currentGameMeta = $derived(
        gameOptions.find((g) => g.id === selectedGame) ?? gameOptions[0],
    );
    const canLaunch = $derived(room.members.length >= currentGameMeta.minPlayers);
</script>

<AppLayout title={`Room ${room.code}`}>
    <div class="flex flex-col gap-6">
        <div class="flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
            <div class="flex flex-wrap items-center gap-3">
                <Link href="/" class={buttonVariants({ variant: 'ghost', size: 'sm' })}>
                    <ArrowLeft class="size-4" aria-hidden="true" />
                    Rooms
                </Link>
                <Separator orientation="vertical" class="hidden h-5 sm:block" />
                <div class="flex items-center gap-2.5">
                    <h1 class="font-mono text-2xl font-semibold tracking-widest sm:text-3xl">
                        {room.code}
                    </h1>
                    <Button
                        variant="outline"
                        size="icon"
                        onclick={() => copyText(room.code, 'code')}
                        aria-label="Copy room code"
                        title="Copy room code"
                    >
                        {#if copied === 'code'}
                            <Check class="size-4 text-emerald-600" aria-hidden="true" />
                        {:else}
                            <Copy class="size-4" aria-hidden="true" />
                        {/if}
                    </Button>
                </div>
                {#if activeMatch}
                    <Badge variant="default">In Match · {activeMatch.gameLabel}</Badge>
                {:else}
                    <Badge variant="secondary">Open Room</Badge>
                {/if}
                {#if myRole === 'spectator'}
                    <Badge variant="outline" class="gap-1">
                        <Eye class="size-3.5" aria-hidden="true" />
                        Spectating
                    </Badge>
                {/if}
            </div>

            <div class="flex items-center gap-2">
                <span
                    class="text-muted-foreground inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-xs"
                >
                    <span
                        class={realtimeStatus === 'live'
                            ? 'size-2 rounded-full bg-emerald-500'
                            : realtimeStatus === 'connecting'
                              ? 'size-2 rounded-full bg-amber-500'
                              : 'size-2 rounded-full bg-zinc-400'}
                    ></span>
                    {realtimeStatus === 'live'
                        ? 'Live'
                        : realtimeStatus === 'connecting'
                          ? 'Connecting'
                          : 'Offline'}
                </span>

                <Link
                    href={`/rooms/${room.code}/membership`}
                    method="delete"
                    as="button"
                    class={buttonVariants({ variant: 'outline', size: 'sm' })}
                >
                    <LogOut class="size-4" aria-hidden="true" />
                    Leave room
                </Link>
            </div>
        </div>

        <div class="grid gap-6 lg:grid-cols-3">
            <div class="flex flex-col gap-6 lg:col-span-2">
                {#if activeMatch}
                    <Card>
                        <CardHeader class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                            <div>
                                <CardTitle class="font-serif text-2xl">
                                    {activeMatch.gameLabel} Match
                                </CardTitle>
                                <CardDescription>
                                    {myRole === 'spectator'
                                        ? 'You joined mid-match as a Spectator. You only see public table state and will be auto-seated next Match.'
                                        : 'Your Seat stays reserved if you refresh or temporarily lose Wi-Fi.'}
                                </CardDescription>
                            </div>
                            {#if isHost}
                                <Button
                                    variant="destructive"
                                    size="sm"
                                    onclick={() => abortMatch(activeMatch.id)}
                                >
                                    <Square class="size-3.5" aria-hidden="true" />
                                    Abort Match
                                </Button>
                            {/if}
                        </CardHeader>
                        <CardContent class="flex flex-col gap-4">
                            {#if activeMatch.game === 'pusoy_dos' && pusoyDosState}
                                <PusoyDosBoard
                                    roomCode={room.code}
                                    {activeMatch}
                                    gameState={pusoyDosState}
                                    myHand={myPusoyDosHand}
                                    {mySeatId}
                                    {myRole}
                                    {onlineIds}
                                />
                            {:else if activeMatch.game === 'tongits' && tongitsState}
                                <TongitsBoard
                                    roomCode={room.code}
                                    {activeMatch}
                                    gameState={tongitsState}
                                    myHand={myTongitsHand}
                                    {mySeatId}
                                    {myRole}
                                    {isHost}
                                    {onlineIds}
                                />
                            {:else if activeMatch.game === 'wordy' && wordyState}
                                <WordyBoard
                                    roomCode={room.code}
                                    matchId={activeMatch.id}
                                    state={wordyState}
                                    seats={activeMatch.seats}
                                    myPlayerId={authPlayer?.id ?? null}
                                    {mySeatId}
                                    mySubmission={myWordySubmission}
                                    isSpectator={myRole === 'spectator'}
                                    {serverNowMs}
                                />
                            {:else}
                                <div class="bg-felt/10 border-felt/20 rounded-xl border border-dashed p-5 text-center">
                                    <p class="text-sm font-medium">
                                        Active {activeMatch.gameLabel} table ready
                                    </p>
                                    <p class="text-muted-foreground mt-1 text-xs">
                                        Game engine mount slot · Match #{activeMatch.id} ·
                                        {mySeatId ? `Your Seat #${mySeatId}` : 'Spectator view'}
                                    </p>
                                </div>
                            {/if}

                            <div class="flex flex-col gap-2">
                                <h3 class="text-sm font-medium">Seats</h3>
                                <ul class="flex flex-col gap-2">
                                    {#each activeMatch.seats as seat (seat.id)}
                                        <li
                                            class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2.5 text-sm {seat.isCurrentTurn
                                                ? 'border-primary bg-accent/50'
                                                : ''}"
                                        >
                                            <div class="flex items-center gap-2.5">
                                                <span
                                                    class={isOnline(seat.playerId)
                                                        ? 'size-2.5 rounded-full bg-emerald-500'
                                                        : 'size-2.5 rounded-full bg-zinc-400'}
                                                    title={isOnline(seat.playerId) ? 'Online' : 'Offline'}
                                                ></span>
                                                <span class="text-muted-foreground font-mono text-xs">
                                                    #{seat.seatOrder + 1}
                                                </span>
                                                <span class="font-medium">{seat.username}</span>
                                                {#if seat.isCurrentTurn}
                                                    <Badge variant="default">Turn</Badge>
                                                {/if}
                                                {#if isSeatFinished(seat.id)}
                                                    <Badge variant="secondary">Finished</Badge>
                                                {/if}
                                                {#if seat.status === 'forfeited'}
                                                    <Badge variant="destructive">Forfeited</Badge>
                                                {/if}
                                            </div>

                                            {#if isHost && seat.status === 'active' && !isSeatFinished(seat.id)}
                                                <div class="flex flex-wrap items-center gap-1.5">
                                                    {#if activeMatch?.game !== 'wordy' && tongitsState?.phase !== 'hand_over'}
                                                        <Button
                                                            variant="outline"
                                                            size="sm"
                                                            onclick={() => skipSeat(seat.id)}
                                                        >
                                                            <SkipForward class="size-3.5" aria-hidden="true" />
                                                            Skip
                                                        </Button>
                                                    {/if}
                                                    <Button
                                                        variant="outline"
                                                        size="sm"
                                                        onclick={() => forfeitSeat(seat.id, false)}
                                                    >
                                                        <Ban class="size-3.5" aria-hidden="true" />
                                                        Forfeit
                                                    </Button>
                                                    {#if seat.playerId !== room.hostId}
                                                        <Button
                                                            variant="ghost"
                                                            size="sm"
                                                            onclick={() => forfeitSeat(seat.id, true)}
                                                        >
                                                            <UserMinus class="size-3.5" aria-hidden="true" />
                                                            Kick
                                                        </Button>
                                                    {/if}
                                                </div>
                                            {/if}
                                        </li>
                                    {/each}
                                </ul>
                            </div>
                        </CardContent>
                    </Card>
                {:else}
                    {#if lastCompletedTongits}
                        <Card class="border-amber-500/40 bg-amber-500/5">
                            <CardHeader class="gap-1">
                                <CardTitle class="flex items-center gap-2 font-serif text-xl">
                                    <Crown class="size-5 text-amber-500" aria-hidden="true" />
                                    {#if lastCompletedTongits.winReason === 'tongits'}
                                        Tongits! {lastCompletedTongits.winnerUsername ?? 'Winner'} won
                                    {:else if lastCompletedTongits.winReason === 'fight_fold'}
                                        Fight (All Folded) — {lastCompletedTongits.winnerUsername ?? 'Winner'} won
                                    {:else if lastCompletedTongits.winReason === 'fight_showdown'}
                                        Fight Showdown — {lastCompletedTongits.winnerUsername ?? 'Winner'} won
                                    {:else if lastCompletedTongits.winReason === 'stock_out'}
                                        Stock-out Showdown — {lastCompletedTongits.winnerUsername ?? 'Winner'} won
                                    {:else}
                                        Tongits Match #{lastCompletedTongits.matchId} completed
                                    {/if}
                                </CardTitle>
                                <CardDescription>
                                    {lastCompletedTongits.turnCount} turn{lastCompletedTongits.turnCount === 1 ? '' : 's'}
                                    {#if lastCompletedTongits.jackpotMode}
                                        · Hit/Jackpot ({lastCompletedTongits.handNumber} hand{lastCompletedTongits.handNumber === 1 ? '' : 's'}, 2-win streak)
                                    {/if}
                                    · {lastCompletedTongits.winnerUsername ?? 'Winner'} deals next Match
                                </CardDescription>
                            </CardHeader>
                            <CardContent>
                                <ol class="flex flex-col gap-2 text-sm">
                                    {#each lastCompletedTongits.standings as entry (entry.seatId)}
                                        <li class="flex flex-col gap-2 rounded-lg border bg-background/80 px-3 py-2.5">
                                            <div class="flex flex-wrap items-center justify-between gap-2">
                                                <div class="flex flex-wrap items-center gap-2">
                                                    <span class="font-mono text-xs font-semibold">#{entry.placement}</span>
                                                    <span class="font-medium">{entry.username}</span>
                                                    {#if entry.playerId === lastCompletedTongits.winnerPlayerId}
                                                        <Badge class="h-5 bg-amber-500 px-1.5 text-[10px] text-zinc-950 hover:bg-amber-500">
                                                            Next Dealer
                                                        </Badge>
                                                    {/if}
                                                    {#if entry.outcome === 'tongits_win'}
                                                        <Badge variant="default" class="h-5 px-1.5 text-[10px]">
                                                            Tongits
                                                        </Badge>
                                                    {:else if entry.isBurned}
                                                        <Badge variant="destructive" class="h-5 px-1.5 text-[10px]">
                                                            Burned
                                                        </Badge>
                                                    {:else if entry.outcome === 'fold'}
                                                        <Badge variant="secondary" class="h-5 px-1.5 text-[10px]">
                                                            Folded
                                                        </Badge>
                                                    {:else if entry.outcome === 'forfeited'}
                                                        <Badge variant="destructive" class="h-5 px-1.5 text-[10px]">
                                                            Forfeited
                                                        </Badge>
                                                    {/if}
                                                </div>
                                                <span class="text-muted-foreground text-xs">
                                                    {#if entry.revealed || lastCompletedTongits.winReason === 'tongits'}
                                                        {entry.handCount} card{entry.handCount === 1 ? '' : 's'} · {entry.deadwood} deadwood
                                                    {:else}
                                                        {entry.handCount} card{entry.handCount === 1 ? '' : 's'} hidden
                                                    {/if}
                                                </span>
                                            </div>

                                            {#if entry.revealed && (entry.secretMelds.length > 0 || entry.deadwoodCards.length > 0)}
                                                <div class="flex flex-wrap items-start gap-2">
                                                    {#each entry.secretMelds as meld, mIdx (mIdx)}
                                                        <div class="bg-muted/40 flex flex-col gap-1 rounded-md border p-1.5">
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
                                                        <div class="flex flex-col gap-1 rounded-md border border-dashed p-1.5">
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
                            </CardContent>
                        </Card>
                    {/if}

                    {#if lastCompletedPusoyDos}
                        <Card class="border-amber-500/40 bg-amber-500/5">
                            <CardHeader class="gap-1">
                                <CardTitle class="flex items-center gap-2 font-serif text-xl">
                                    <Crown class="size-5 text-amber-500" aria-hidden="true" />
                                    Last Pusoy Dos Match Standings
                                </CardTitle>
                                <CardDescription>Match #{lastCompletedPusoyDos.matchId} completed</CardDescription>
                            </CardHeader>
                            <CardContent>
                                <ol class="flex flex-col gap-1.5 text-sm">
                                    {#each lastCompletedPusoyDos.standings as entry (entry.seatId)}
                                        <li class="flex items-center justify-between gap-2 rounded-lg border bg-background/80 px-3 py-2">
                                            <div class="flex items-center gap-2">
                                                <span class="font-mono text-xs font-semibold">#{entry.placement}</span>
                                                <span class="font-medium">{entry.username}</span>
                                                {#if entry.outcome === 'win'}
                                                    <Badge class="h-5 bg-amber-500 px-1.5 text-[10px] text-zinc-950 hover:bg-amber-500">
                                                        Winner
                                                    </Badge>
                                                {:else if entry.outcome === 'forfeited'}
                                                    <Badge variant="destructive" class="h-5 px-1.5 text-[10px]">
                                                        Forfeited
                                                    </Badge>
                                                {/if}
                                            </div>
                                            <span class="text-muted-foreground text-xs">
                                                {entry.cardsRemaining} card{entry.cardsRemaining === 1 ? '' : 's'} left
                                                {#if entry.highestCard}
                                                    · high {formatCard(entry.highestCard)}
                                                {/if}
                                            </span>
                                        </li>
                                    {/each}
                                </ol>
                            </CardContent>
                        </Card>
                    {/if}

                    {#if completedWordyMatch && dismissedCompletedMatchId !== completedWordyMatch.id}
                        <WordyBoard
                            roomCode={room.code}
                            matchId={completedWordyMatch.id}
                            state={completedWordyMatch.state}
                            seats={completedWordyMatch.seats}
                            myPlayerId={authPlayer?.id ?? null}
                            mySeatId={null}
                            mySubmission={null}
                            isSpectator={myRole === 'spectator'}
                            onBackToRoom={() => (dismissedCompletedMatchId = completedWordyMatch.id)}
                        />
                    {/if}
                    <Card>
                        <CardHeader>
                            <div class="flex items-center justify-between gap-2">
                                <CardTitle class="flex items-center gap-2 font-serif text-2xl">
                                    <Settings2 class="size-5" aria-hidden="true" />
                                    {isHost ? 'Next Match Setup' : `Waiting for ${room.host.username}`}
                                </CardTitle>
                                <Badge variant="outline">{currentGameMeta.range}</Badge>
                            </div>
                            <CardDescription>
                                {isHost
                                    ? 'Choose the next Game and rule tweaks, then launch when everyone is in.'
                                    : `The Host has selected ${room.selectedGameLabel}.`}
                            </CardDescription>
                        </CardHeader>

                        <CardContent class="flex flex-col gap-5">
                            {#if isHost}
                                <div class="grid gap-2 sm:grid-cols-3">
                                    {#each gameOptions as option (option.id)}
                                        <button
                                            type="button"
                                            onclick={() => (selectedGame = option.id)}
                                            class="rounded-lg border p-3 text-left transition-colors {selectedGame ===
                                            option.id
                                                ? 'border-primary bg-accent text-accent-foreground'
                                                : 'hover:bg-muted/50'}"
                                        >
                                            <div class="font-medium">{option.label}</div>
                                            <div class="text-muted-foreground text-xs">{option.range}</div>
                                        </button>
                                    {/each}
                                </div>

                                {#if selectedGame === 'wordy'}
                                    <div class="grid gap-4 sm:grid-cols-3">
                                        <div class="flex flex-col gap-1.5">
                                            <Label for="rack-size">Rack size</Label>
                                            <Input
                                                id="rack-size"
                                                type="number"
                                                min={7}
                                                max={26}
                                                bind:value={settingsDraft.wordy.rack_size}
                                            />
                                        </div>
                                        <div class="flex flex-col gap-1.5">
                                            <Label for="round-seconds">Round seconds</Label>
                                            <Input
                                                id="round-seconds"
                                                type="number"
                                                min={5}
                                                max={120}
                                                bind:value={settingsDraft.wordy.round_seconds}
                                            />
                                        </div>
                                        <div class="flex flex-col gap-1.5">
                                            <Label for="target-wins">Target wins</Label>
                                            <Input
                                                id="target-wins"
                                                type="number"
                                                min={1}
                                                max={15}
                                                bind:value={settingsDraft.wordy.target_wins}
                                            />
                                        </div>
                                    </div>
                                {:else if selectedGame === 'pusoy_dos'}
                                    <div class="grid gap-4 sm:grid-cols-2">
                                        <div class="flex flex-col gap-1.5">
                                            <Label for="flush-tiebreak">Flush tie-breaker</Label>
                                            <select
                                                id="flush-tiebreak"
                                                bind:value={settingsDraft.pusoy_dos.flush_tiebreak}
                                                class="border-input bg-background h-9 rounded-md border px-3 text-sm"
                                            >
                                                <option value="rank_first">Rank first (default)</option>
                                                <option value="suit_first">Suit first (♣ &lt; ♠ &lt; ♥ &lt; ♦)</option>
                                            </select>
                                        </div>
                                        <div class="flex flex-col gap-1.5">
                                            <Label for="straight-order">Straight hierarchy</Label>
                                            <select
                                                id="straight-order"
                                                bind:value={settingsDraft.pusoy_dos.straight_order}
                                                class="border-input bg-background h-9 rounded-md border px-3 text-sm"
                                            >
                                                <option value="ace_high">10-J-Q-K-A highest (default)</option>
                                                <option value="ace_low">2-3-4-5-6 highest</option>
                                            </select>
                                        </div>
                                        <div class="flex flex-col gap-1.5">
                                            <Label for="end-mode">Win mode</Label>
                                            <select
                                                id="end-mode"
                                                bind:value={settingsDraft.pusoy_dos.end_mode}
                                                class="border-input bg-background h-9 rounded-md border px-3 text-sm"
                                            >
                                                <option value="first_out">First-Out (default)</option>
                                                <option value="play_to_last">Play-to-Last</option>
                                            </select>
                                        </div>
                                        <label class="flex items-center gap-2 pt-6 text-sm">
                                            <input
                                                type="checkbox"
                                                bind:checked={settingsDraft.pusoy_dos.bombs_enabled}
                                                class="accent-primary size-4"
                                            />
                                            <span>Enable Bombs (4-of-a-kind or Straight Flush beats single 2)</span>
                                        </label>
                                    </div>
                                {:else}
                                    <label class="flex items-center gap-2 text-sm">
                                        <input
                                            type="checkbox"
                                            bind:checked={settingsDraft.tongits.jackpot_mode}
                                            class="accent-primary size-4"
                                        />
                                        <span>Hit / Jackpot mode (2 consecutive hand wins completes the Match)</span>
                                    </label>
                                {/if}

                                {#if pageErrors.match}
                                    <p class="text-destructive text-sm" role="alert">{pageErrors.match}</p>
                                {/if}

                                <div class="flex flex-wrap items-center justify-between gap-3 pt-1">
                                    <div class="flex items-center gap-2">
                                        <Button
                                            variant="secondary"
                                            onclick={saveSettings}
                                            disabled={savingSettings}
                                        >
                                            {savingSettings ? 'Saving...' : 'Save Settings'}
                                        </Button>
                                        {#if settingsSaved}
                                            <span class="text-xs text-emerald-600">Saved</span>
                                        {/if}
                                    </div>

                                    <Button onclick={launchMatch} disabled={launching || !canLaunch}>
                                        <Play class="size-4" aria-hidden="true" />
                                        {launching ? 'Launching...' : `Launch ${currentGameMeta.label}`}
                                    </Button>
                                </div>
                                {#if !canLaunch}
                                    <p class="text-muted-foreground text-xs">
                                        Waiting for at least {currentGameMeta.minPlayers} players to join before launching.
                                    </p>
                                {/if}
                            {:else}
                                <div class="bg-muted/40 rounded-lg p-4 text-sm">
                                    <p class="font-medium">Selected Game: {room.selectedGameLabel}</p>
                                    {#if room.selectedGame === 'wordy'}
                                        <p class="text-muted-foreground mt-1 text-xs">
                                            Rack {room.settings.wordy.rack_size} letters ·
                                            {room.settings.wordy.round_seconds}s timer · First to
                                            {room.settings.wordy.target_wins} wins
                                        </p>
                                    {:else if room.selectedGame === 'pusoy_dos'}
                                        <p class="text-muted-foreground mt-1 text-xs">
                                            Flush: {room.settings.pusoy_dos.flush_tiebreak === 'suit_first'
                                                ? 'Suit first'
                                                : 'Rank first'} ·
                                            Straight: {room.settings.pusoy_dos.straight_order === 'ace_low'
                                                ? '2-3-4-5-6 high'
                                                : '10-J-Q-K-A high'} ·
                                            Bombs: {room.settings.pusoy_dos.bombs_enabled ? 'On' : 'Off'} ·
                                            {room.settings.pusoy_dos.end_mode === 'play_to_last'
                                                ? 'Play-to-Last'
                                                : 'First-Out'}
                                        </p>
                                    {:else}
                                        <p class="text-muted-foreground mt-1 text-xs">
                                            Mode: {room.settings.tongits.jackpot_mode
                                                ? 'Hit / Jackpot (2 consecutive hand wins)'
                                                : 'Single-Hand'}
                                        </p>
                                    {/if}
                                </div>
                            {/if}
                        </CardContent>
                    </Card>
                {/if}
            </div>

            <aside class="flex flex-col gap-6">
                <Card>
                    <CardHeader class="gap-1">
                        <CardTitle class="flex items-center gap-2 text-base">
                            <Users class="size-4" aria-hidden="true" />
                            Players ({room.members.length})
                        </CardTitle>
                        <CardDescription>Live online status across the room.</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <ul class="flex flex-col gap-2">
                            {#each room.members as member (member.id)}
                                <li class="flex items-center justify-between gap-2 text-sm">
                                    <div class="flex min-w-0 items-center gap-2">
                                        <span
                                            class={isOnline(member.playerId)
                                                ? 'size-2.5 shrink-0 rounded-full bg-emerald-500'
                                                : 'size-2.5 shrink-0 rounded-full bg-zinc-400'}
                                            title={isOnline(member.playerId) ? 'Online' : 'Offline'}
                                        ></span>
                                        <span class="truncate font-medium">{member.username}</span>
                                        {#if member.isHost}
                                            <Crown
                                                class="size-3.5 shrink-0 text-amber-500"
                                                aria-label="Host"
                                            />
                                        {/if}
                                    </div>
                                    <Badge variant={member.role === 'seated' ? 'secondary' : 'outline'}>
                                        {member.role === 'seated' ? 'Seated' : 'Spectator'}
                                    </Badge>
                                </li>
                            {/each}
                        </ul>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader class="gap-1">
                        <CardTitle class="flex items-center gap-2 text-base">
                            <QrCode class="size-4" aria-hidden="true" />
                            Scan to Join
                        </CardTitle>
                        <CardDescription>Friends on the same Wi-Fi can scan straight into this Room.</CardDescription>
                    </CardHeader>
                    <CardContent class="flex flex-col items-center gap-3">
                        <div class="overflow-hidden rounded-xl border bg-white p-2 shadow-xs">
                            <!-- Server-generated inline SVG from qrcode crate for the Room URL -->
                            {@html qrSvg}
                        </div>
                        <div class="flex w-full items-center gap-2">
                            <Input value={roomUrl} readonly class="font-mono text-xs" />
                            <Button
                                variant="outline"
                                size="icon"
                                onclick={() => copyText(roomUrl, 'url')}
                                aria-label="Copy room link"
                                title="Copy room link"
                            >
                                {#if copied === 'url'}
                                    <Check class="size-4 text-emerald-600" aria-hidden="true" />
                                {:else}
                                    <Copy class="size-4" aria-hidden="true" />
                                {/if}
                            </Button>
                        </div>
                    </CardContent>
                </Card>

                <RoomChat
                    roomCode={room.code}
                    messages={chatMessages}
                    {currentPlayerId}
                    onMessageSent={mergeMessage}
                />
            </aside>
        </div>
    </div>
</AppLayout>
