<script lang="ts">
    import { Link, router } from '@inertiajs/svelte';
    import { ArrowLeft, Club, Layers, Sparkles, Trophy, Type, User } from '@lucide/svelte';
    import { PlayingCard, cardKey } from '@/components/cards';
    import { Badge } from '@/components/ui/badge';
    import { Button } from '@/components/ui/button';
    import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
    import AppLayout from '@/layouts/AppLayout.svelte';
    import type {
        AuthPlayer,
        GameKind,
        PusoyDosBestHandRow,
        RecentMatchView,
        StatsPeriod,
        TongitsBestMeldRow,
    } from '@/types';

    interface PlayerOverallRecord {
        matchesPlayed: number;
        wins: number;
        losses: number;
        winRate: number;
    }

    interface PlayerGameBreakdown {
        game: GameKind;
        gameLabel: string;
        matchesPlayed: number;
        wins: number;
        winRate: number;
    }

    interface PlayerWordyHighlights {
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

    interface PlayerPusoyDosHighlights {
        matchesPlayed: number;
        wins: number;
        winRate: number;
        avgCardsRemainingOnLoss: number;
        bestHand: PusoyDosBestHandRow | null;
    }

    interface PlayerTongitsHighlights {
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

    interface Props {
        period: StatsPeriod;
        profile: AuthPlayer;
        overall: PlayerOverallRecord;
        gameBreakdown: PlayerGameBreakdown[];
        wordyHighlights: PlayerWordyHighlights;
        pusoyDosHighlights: PlayerPusoyDosHighlights;
        tongitsHighlights: PlayerTongitsHighlights;
        recentMatches: RecentMatchView[];
    }

    let {
        period,
        profile,
        overall,
        gameBreakdown,
        wordyHighlights,
        pusoyDosHighlights,
        tongitsHighlights,
        recentMatches,
    }: Props = $props();

    function switchPeriod(nextPeriod: StatsPeriod) {
        router.get(
            `/players/${profile.id}`,
            { period: nextPeriod },
            { preserveState: true, preserveScroll: true },
        );
    }

    function formatShortDateTime(iso: string): string {
        const parsed = new Date(iso);
        if (Number.isNaN(parsed.getTime())) {
            return iso;
        }
        return parsed.toLocaleString(undefined, {
            month: 'short',
            day: 'numeric',
            hour: '2-digit',
            minute: '2-digit',
        });
    }
</script>

<AppLayout title={`${profile.username} · Stats`}>
    <div class="flex flex-col gap-6">
        <div class="flex flex-col gap-4">
            <Link
                href="/stats"
                class="text-muted-foreground hover:text-foreground inline-flex w-fit items-center gap-1.5 text-sm transition-colors"
            >
                <ArrowLeft class="size-4" aria-hidden="true" />
                Back to Stats
            </Link>

            <div class="flex flex-col justify-between gap-4 sm:flex-row sm:items-end">
                <div class="flex items-center gap-3">
                    <span
                        class="bg-felt text-felt-foreground flex size-12 shrink-0 items-center justify-center rounded-full shadow-xs"
                    >
                        <User class="size-6" aria-hidden="true" />
                    </span>
                    <div class="flex flex-col gap-0.5">
                        <div class="flex flex-wrap items-center gap-1.5">
                            <Badge variant="secondary" class="w-fit text-[11px]">Player Profile</Badge>
                            {#if profile.role === 'admin'}
                                <Badge variant="outline" class="w-fit text-[11px]">Admin</Badge>
                            {/if}
                            {#if profile.isBanned}
                                <Badge variant="destructive" class="w-fit text-[11px]">Banned</Badge>
                            {/if}
                        </div>
                        <h1 class="font-serif text-3xl tracking-tight sm:text-4xl">{profile.username}</h1>
                    </div>
                </div>

                <div
                    role="group"
                    aria-label="Time period filter"
                    class="bg-muted inline-flex w-fit items-center rounded-lg border p-1"
                >
                    <Button
                        variant={period === 'all' ? 'default' : 'ghost'}
                        size="sm"
                        onclick={() => switchPeriod('all')}
                        aria-pressed={period === 'all'}
                    >
                        All-Time
                    </Button>
                    <Button
                        variant={period === 'today' ? 'default' : 'ghost'}
                        size="sm"
                        onclick={() => switchPeriod('today')}
                        aria-pressed={period === 'today'}
                    >
                        Today
                    </Button>
                </div>
            </div>
        </div>

        <section class="grid grid-cols-2 gap-3 sm:grid-cols-4">
            <Card class="gap-1 py-4">
                <CardHeader class="px-4 pb-0">
                    <CardDescription>Matches Played</CardDescription>
                </CardHeader>
                <CardContent class="px-4">
                    <p class="text-2xl font-semibold tabular-nums">{overall.matchesPlayed}</p>
                </CardContent>
            </Card>
            <Card class="gap-1 py-4">
                <CardHeader class="px-4 pb-0">
                    <CardDescription>Wins</CardDescription>
                </CardHeader>
                <CardContent class="px-4">
                    <p class="text-2xl font-semibold tabular-nums">{overall.wins}</p>
                </CardContent>
            </Card>
            <Card class="gap-1 py-4">
                <CardHeader class="px-4 pb-0">
                    <CardDescription>Losses</CardDescription>
                </CardHeader>
                <CardContent class="px-4">
                    <p class="text-2xl font-semibold tabular-nums">{overall.losses}</p>
                </CardContent>
            </Card>
            <Card class="gap-1 py-4">
                <CardHeader class="px-4 pb-0">
                    <CardDescription>Win Rate</CardDescription>
                </CardHeader>
                <CardContent class="px-4">
                    <p class="text-2xl font-semibold tabular-nums">{overall.winRate.toFixed(1)}%</p>
                </CardContent>
            </Card>
        </section>

        <section class="grid gap-4 sm:grid-cols-3">
            {#each gameBreakdown as entry (entry.game)}
                <Card class="gap-3 py-5">
                    <CardHeader class="px-5">
                        <div class="flex items-center justify-between gap-2">
                            <span class="bg-secondary text-secondary-foreground flex size-9 items-center justify-center rounded-lg">
                                {#if entry.game === 'pusoy_dos'}
                                    <Club class="size-4.5" aria-hidden="true" />
                                {:else if entry.game === 'tongits'}
                                    <Layers class="size-4.5" aria-hidden="true" />
                                {:else}
                                    <Type class="size-4.5" aria-hidden="true" />
                                {/if}
                            </span>
                            <Badge variant="outline" class="tabular-nums">{entry.winRate.toFixed(1)}% win</Badge>
                        </div>
                        <CardTitle class="text-base">{entry.gameLabel}</CardTitle>
                    </CardHeader>
                    <CardContent class="flex items-center justify-between px-5 text-sm">
                        <span class="text-muted-foreground">
                            {entry.matchesPlayed} {entry.matchesPlayed === 1 ? 'match' : 'matches'}
                        </span>
                        <span class="font-semibold tabular-nums">{entry.wins} wins</span>
                    </CardContent>
                </Card>
            {/each}
        </section>

        <section class="grid gap-6 lg:grid-cols-5">
            <Card class="gap-4 py-5 lg:col-span-2">
                <CardHeader class="px-5">
                    <CardTitle class="flex items-center gap-2 text-lg">
                        <Sparkles class="size-4 text-amber-500" aria-hidden="true" />
                        Personal Highlights
                    </CardTitle>
                    <CardDescription>
                        Highlights across Wordy, Pusoy Dos, and Tongits ({period === 'all'
                            ? 'All-Time'
                            : 'Today UTC'}).
                    </CardDescription>
                </CardHeader>
                <CardContent class="flex flex-col gap-3 px-5">
                    <div class="bg-muted/30 flex items-center justify-between rounded-lg border p-3 text-sm">
                        <span class="text-muted-foreground">Longest Valid Word</span>
                        {#if wordyHighlights.longestValidWord}
                            <span class="font-mono font-semibold uppercase">
                                {wordyHighlights.longestValidWord}
                                <span class="text-muted-foreground ml-1 font-sans text-xs font-normal">
                                    ({wordyHighlights.longestValidWordLength})
                                </span>
                            </span>
                        {:else}
                            <span class="text-muted-foreground">—</span>
                        {/if}
                    </div>
                    <div class="bg-muted/30 flex items-center justify-between rounded-lg border p-3 text-sm">
                        <span class="text-muted-foreground">Wordy Round Wins</span>
                        <span class="font-semibold tabular-nums">{wordyHighlights.roundWins}</span>
                    </div>
                    <div class="bg-muted/30 flex items-center justify-between rounded-lg border p-3 text-sm">
                        <span class="text-muted-foreground">Avg Valid Length</span>
                        <span class="font-semibold tabular-nums">
                            {wordyHighlights.avgValidWordLength.toFixed(1)} letters
                        </span>
                    </div>
                    <div class="bg-muted/30 flex items-center justify-between rounded-lg border p-3 text-sm">
                        <span class="text-muted-foreground">Submission Accuracy</span>
                        <span class="font-semibold tabular-nums">
                            {wordyHighlights.validAccuracyPct.toFixed(1)}%
                            <span class="text-muted-foreground ml-1 text-xs font-normal">
                                ({wordyHighlights.validSubmissions}/{wordyHighlights.totalSubmissions})
                            </span>
                        </span>
                    </div>

                    <div class="border-t pt-3">
                        <p class="mb-2 flex items-center gap-1.5 text-xs font-semibold tracking-wide uppercase">
                            <Club class="size-3.5 text-emerald-600 dark:text-emerald-400" aria-hidden="true" />
                            Pusoy Dos
                        </p>
                        <div class="flex flex-col gap-2">
                            <div class="bg-muted/30 flex items-center justify-between rounded-lg border p-3 text-sm">
                                <span class="text-muted-foreground">Record</span>
                                <span class="font-semibold tabular-nums">
                                    {pusoyDosHighlights.wins}W / {pusoyDosHighlights.matchesPlayed}M
                                    <span class="text-muted-foreground ml-1 text-xs font-normal">
                                        ({pusoyDosHighlights.winRate.toFixed(1)}%)
                                    </span>
                                </span>
                            </div>
                            <div class="bg-muted/30 flex items-center justify-between rounded-lg border p-3 text-sm">
                                <span class="text-muted-foreground">Avg Cards Left (Loss)</span>
                                <span class="font-semibold tabular-nums">
                                    {pusoyDosHighlights.avgCardsRemainingOnLoss.toFixed(1)}
                                </span>
                            </div>
                            <div class="bg-muted/30 flex flex-col gap-2 rounded-lg border p-3 text-sm">
                                <div class="flex items-center justify-between gap-2">
                                    <span class="text-muted-foreground">Best 5-Card Hand</span>
                                    {#if pusoyDosHighlights.bestHand}
                                        <Badge variant="secondary">
                                            {pusoyDosHighlights.bestHand.categoryLabel}
                                        </Badge>
                                    {:else}
                                        <span class="text-muted-foreground">—</span>
                                    {/if}
                                </div>
                                {#if pusoyDosHighlights.bestHand}
                                    <div class="flex flex-nowrap items-center gap-1 overflow-x-auto py-0.5">
                                        {#each pusoyDosHighlights.bestHand.cards as card (cardKey(card))}
                                            <PlayingCard {card} size="sm" class="w-10 sm:w-11" />
                                        {/each}
                                    </div>
                                    <span class="text-muted-foreground text-xs">
                                        Played {formatShortDateTime(pusoyDosHighlights.bestHand.achievedAt)}
                                    </span>
                                {/if}
                            </div>
                        </div>
                    </div>

                    <div class="border-t pt-3">
                        <p class="mb-2 flex items-center gap-1.5 text-xs font-semibold tracking-wide uppercase">
                            <Layers class="size-3.5 text-emerald-600 dark:text-emerald-400" aria-hidden="true" />
                            Tongits
                        </p>
                        <div class="flex flex-col gap-2">
                            <div class="bg-muted/30 flex items-center justify-between rounded-lg border p-3 text-sm">
                                <span class="text-muted-foreground">Record</span>
                                <span class="font-semibold tabular-nums">
                                    {tongitsHighlights.wins}W / {tongitsHighlights.matchesPlayed}M
                                    <span class="text-muted-foreground ml-1 text-xs font-normal">
                                        ({tongitsHighlights.winRate.toFixed(1)}%)
                                    </span>
                                </span>
                            </div>
                            <div class="bg-muted/30 flex items-center justify-between rounded-lg border p-3 text-sm">
                                <span class="text-muted-foreground">Tongits / Fight Wins</span>
                                <span class="font-semibold tabular-nums">
                                    {tongitsHighlights.tongitsWins} / {tongitsHighlights.fightWins}
                                </span>
                            </div>
                            <div class="bg-muted/30 flex items-center justify-between rounded-lg border p-3 text-sm">
                                <span class="text-muted-foreground">Times Burned</span>
                                <span class="font-semibold tabular-nums">{tongitsHighlights.timesBurned}</span>
                            </div>
                            <div class="bg-muted/30 flex items-center justify-between rounded-lg border p-3 text-sm">
                                <span class="text-muted-foreground">Longest Win Streak</span>
                                <span class="font-semibold tabular-nums">{tongitsHighlights.longestWinStreak}</span>
                            </div>
                            <div class="bg-muted/30 flex items-center justify-between rounded-lg border p-3 text-sm">
                                <span class="text-muted-foreground">Fastest Tongits</span>
                                {#if tongitsHighlights.fastestTongitsTurns !== null}
                                    <span class="font-semibold tabular-nums">
                                        {tongitsHighlights.fastestTongitsTurns}
                                        {tongitsHighlights.fastestTongitsTurns === 1 ? 'turn' : 'turns'}
                                    </span>
                                {:else}
                                    <span class="text-muted-foreground">—</span>
                                {/if}
                            </div>
                            <div class="bg-muted/30 flex flex-col gap-2 rounded-lg border p-3 text-sm">
                                <div class="flex items-center justify-between gap-2">
                                    <span class="text-muted-foreground">Best Meld</span>
                                    {#if tongitsHighlights.bestMeld}
                                        <Badge variant="secondary">
                                            {tongitsHighlights.bestMeld.kind === 'set'
                                                ? '4-of-a-Kind'
                                                : `${tongitsHighlights.bestMeld.size}-Card Run`}
                                        </Badge>
                                    {:else}
                                        <span class="text-muted-foreground">—</span>
                                    {/if}
                                </div>
                                {#if tongitsHighlights.bestMeld}
                                    <div class="flex flex-nowrap items-center gap-1 overflow-x-auto py-0.5">
                                        {#each tongitsHighlights.bestMeld.cards as card (cardKey(card))}
                                            <PlayingCard {card} size="sm" class="w-10 sm:w-11" />
                                        {/each}
                                    </div>
                                    <span class="text-muted-foreground text-xs">
                                        Played {formatShortDateTime(tongitsHighlights.bestMeld.achievedAt)}
                                    </span>
                                {/if}
                            </div>
                        </div>
                    </div>
                </CardContent>
            </Card>

            <Card class="gap-4 py-5 lg:col-span-3">
                <CardHeader class="px-5">
                    <CardTitle class="flex items-center gap-2 text-lg">
                        <Trophy class="size-4 text-emerald-600 dark:text-emerald-400" aria-hidden="true" />
                        Recent Completed Matches
                    </CardTitle>
                    <CardDescription>Latest finished matches featuring {profile.username}.</CardDescription>
                </CardHeader>
                <CardContent class="px-5">
                    {#if recentMatches.length === 0}
                        <p class="text-muted-foreground rounded-lg border border-dashed py-8 text-center text-sm">
                            No completed matches in this period yet.
                        </p>
                    {:else}
                        <ul class="flex flex-col gap-3">
                            {#each recentMatches as match (match.id)}
                                <li class="bg-muted/30 flex flex-col gap-2 rounded-lg border p-3 text-sm">
                                    <div class="flex flex-wrap items-center justify-between gap-2">
                                        <div class="flex items-center gap-2">
                                            <Badge variant="outline">{match.gameLabel}</Badge>
                                            <Badge variant={match.winnerId === profile.id ? 'default' : 'secondary'}>
                                                {match.winnerId === profile.id ? 'Won' : 'Played'}
                                            </Badge>
                                            <span class="text-muted-foreground font-mono text-xs">
                                                {match.roomCode}
                                            </span>
                                        </div>
                                        <span class="text-muted-foreground text-xs">
                                            {formatShortDateTime(match.endedAt)}
                                        </span>
                                    </div>
                                    <div class="flex flex-wrap items-center gap-2 text-xs">
                                        <span class="text-muted-foreground">Players:</span>
                                        {#each match.players as p (p.playerId)}
                                            <Link
                                                href={`/players/${p.playerId}`}
                                                class={`underline-offset-4 hover:underline ${p.isWinner ? 'text-foreground font-semibold' : 'text-muted-foreground hover:text-foreground'}`}
                                            >
                                                {p.username}{p.isWinner ? ' ★' : ''}
                                            </Link>
                                        {/each}
                                    </div>
                                </li>
                            {/each}
                        </ul>
                    {/if}
                </CardContent>
            </Card>
        </section>
    </div>
</AppLayout>
