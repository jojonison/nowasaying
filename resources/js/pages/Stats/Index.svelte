<script lang="ts">
    import { Link, router } from '@inertiajs/svelte';
    import { Club, Crown, Layers, Medal, Sparkles, Trophy, Type } from '@lucide/svelte';
    import { PlayingCard, cardKey } from '@/components/cards';
    import { Badge } from '@/components/ui/badge';
    import { Button } from '@/components/ui/button';
    import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
    import AppLayout from '@/layouts/AppLayout.svelte';
    import type {
        OverallStatsView,
        PusoyDosStatsView,
        StatsPeriod,
        StatsTab,
        WordyStatsView,
    } from '@/types';

    interface Props {
        period: StatsPeriod;
        tab: StatsTab;
        overall: OverallStatsView | null;
        wordy: WordyStatsView | null;
        pusoyDos: PusoyDosStatsView | null;
        tongits: unknown;
    }

    let { period, tab, overall, wordy, pusoyDos, tongits }: Props = $props();

    const tabs: { id: StatsTab; label: string; icon: typeof Trophy }[] = [
        { id: 'overall', label: 'Overall', icon: Trophy },
        { id: 'wordy', label: 'Wordy', icon: Type },
        { id: 'pusoy_dos', label: 'Pusoy Dos', icon: Club },
        { id: 'tongits', label: 'Tongits', icon: Layers },
    ];

    function visitStats(nextPeriod: StatsPeriod, nextTab: StatsTab) {
        router.get(
            '/stats',
            { period: nextPeriod, tab: nextTab },
            { preserveState: true, preserveScroll: true },
        );
    }

    function formatShortDate(iso: string): string {
        const parsed = new Date(iso);
        if (Number.isNaN(parsed.getTime())) {
            return iso;
        }
        return parsed.toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' });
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

    function rankBadgeClasses(rank: number): string {
        if (rank === 1) {
            return 'bg-amber-500/15 text-amber-700 border-amber-500/30 dark:text-amber-300';
        }
        if (rank === 2) {
            return 'bg-slate-400/15 text-slate-700 border-slate-400/30 dark:text-slate-300';
        }
        if (rank === 3) {
            return 'bg-orange-600/15 text-orange-700 border-orange-600/30 dark:text-orange-300';
        }
        return 'bg-secondary text-muted-foreground border-transparent';
    }
</script>

<AppLayout title="Stats">
    <div class="flex flex-col gap-6">
        <div class="flex flex-col justify-between gap-4 sm:flex-row sm:items-end">
            <div class="flex flex-col gap-1.5">
                <Badge variant="secondary" class="w-fit gap-1.5">
                    <Trophy class="size-3.5" aria-hidden="true" />
                    Leaderboards &amp; Records
                </Badge>
                <h1 class="font-serif text-3xl tracking-tight sm:text-4xl">Game Night Stats</h1>
                <p class="text-muted-foreground text-sm">
                    Completed matches only—active and host-aborted games never count toward records.
                </p>
            </div>

            <div
                role="group"
                aria-label="Time period filter"
                class="bg-muted inline-flex w-fit items-center rounded-lg border p-1"
            >
                <Button
                    variant={period === 'all' ? 'default' : 'ghost'}
                    size="sm"
                    onclick={() => visitStats('all', tab)}
                    aria-pressed={period === 'all'}
                >
                    All-Time
                </Button>
                <Button
                    variant={period === 'today' ? 'default' : 'ghost'}
                    size="sm"
                    onclick={() => visitStats('today', tab)}
                    aria-pressed={period === 'today'}
                >
                    Today
                </Button>
            </div>
        </div>

        <nav
            aria-label="Stats tabs"
            class="border-border flex flex-wrap gap-2 border-b pb-3"
        >
            {#each tabs as item (item.id)}
                <Button
                    variant={tab === item.id ? 'default' : 'outline'}
                    size="sm"
                    onclick={() => visitStats(period, item.id)}
                    aria-current={tab === item.id ? 'page' : undefined}
                >
                    <item.icon class="size-4" aria-hidden="true" />
                    {item.label}
                </Button>
            {/each}
        </nav>

        {#if tab === 'overall' && overall}
            <section class="grid grid-cols-2 gap-3 sm:grid-cols-4">
                <Card class="gap-1 py-4">
                    <CardHeader class="px-4 pb-0">
                        <CardDescription>Completed Matches</CardDescription>
                    </CardHeader>
                    <CardContent class="px-4">
                        <p class="text-2xl font-semibold tabular-nums">{overall.summary.totalMatches}</p>
                    </CardContent>
                </Card>
                <Card class="gap-1 py-4">
                    <CardHeader class="px-4 pb-0">
                        <CardDescription>Players Ranked</CardDescription>
                    </CardHeader>
                    <CardContent class="px-4">
                        <p class="text-2xl font-semibold tabular-nums">{overall.summary.activePlayers}</p>
                    </CardContent>
                </Card>
                <Card class="gap-1 py-4">
                    <CardHeader class="px-4 pb-0">
                        <CardDescription>Wordy Matches</CardDescription>
                    </CardHeader>
                    <CardContent class="px-4">
                        <p class="text-2xl font-semibold tabular-nums">{overall.summary.wordyMatches}</p>
                    </CardContent>
                </Card>
                <Card class="gap-1 py-4">
                    <CardHeader class="px-4 pb-0">
                        <CardDescription>Card Matches</CardDescription>
                    </CardHeader>
                    <CardContent class="px-4">
                        <p class="text-2xl font-semibold tabular-nums">
                            {overall.summary.pusoyDosMatches + overall.summary.tongitsMatches}
                        </p>
                    </CardContent>
                </Card>
            </section>

            <section class="grid gap-6 lg:grid-cols-5">
                <Card class="gap-4 py-5 lg:col-span-3">
                    <CardHeader class="px-5">
                        <CardTitle class="flex items-center gap-2 text-lg">
                            <Crown class="size-4 text-amber-500" aria-hidden="true" />
                            Overall Leaderboard
                        </CardTitle>
                        <CardDescription>
                            Ranked by match wins, win rate, and matches played ({period === 'all' ? 'All-Time' : 'Today UTC'}).
                        </CardDescription>
                    </CardHeader>
                    <CardContent class="px-5">
                        {#if overall.leaderboard.length === 0}
                            <p class="text-muted-foreground rounded-lg border border-dashed py-8 text-center text-sm">
                                No completed matches recorded for this period yet.
                            </p>
                        {:else}
                            <div class="overflow-x-auto">
                                <table class="w-full text-sm">
                                    <thead>
                                        <tr class="text-muted-foreground border-b text-left text-xs uppercase">
                                            <th class="pr-3 pb-2 font-medium">Rank</th>
                                            <th class="pr-3 pb-2 font-medium">Player</th>
                                            <th class="px-2 pb-2 text-right font-medium">Wins</th>
                                            <th class="px-2 pb-2 text-right font-medium">Played</th>
                                            <th class="pb-2 pl-2 text-right font-medium">Win Rate</th>
                                        </tr>
                                    </thead>
                                    <tbody class="divide-y">
                                        {#each overall.leaderboard as row (row.playerId)}
                                            <tr class="hover:bg-muted/50 transition-colors">
                                                <td class="py-2.5 pr-3">
                                                    <span
                                                        class={`inline-flex size-7 items-center justify-center rounded-full border text-xs font-semibold tabular-nums ${rankBadgeClasses(row.rank)}`}
                                                    >
                                                        {row.rank}
                                                    </span>
                                                </td>
                                                <td class="py-2.5 pr-3 font-medium">
                                                    <Link
                                                        href={`/players/${row.playerId}`}
                                                        class="hover:text-primary underline-offset-4 hover:underline"
                                                    >
                                                        {row.username}
                                                    </Link>
                                                </td>
                                                <td class="px-2 py-2.5 text-right font-semibold tabular-nums">
                                                    {row.wins}
                                                </td>
                                                <td class="text-muted-foreground px-2 py-2.5 text-right tabular-nums">
                                                    {row.matchesPlayed}
                                                </td>
                                                <td class="py-2.5 pl-2 text-right tabular-nums">
                                                    {row.winRate.toFixed(1)}%
                                                </td>
                                            </tr>
                                        {/each}
                                    </tbody>
                                </table>
                            </div>
                        {/if}
                    </CardContent>
                </Card>

                <Card class="gap-4 py-5 lg:col-span-2">
                    <CardHeader class="px-5">
                        <CardTitle class="text-lg">Recent Completed Matches</CardTitle>
                        <CardDescription>Latest 20 finished matches across all games.</CardDescription>
                    </CardHeader>
                    <CardContent class="px-5">
                        {#if overall.recentMatches.length === 0}
                            <p class="text-muted-foreground rounded-lg border border-dashed py-8 text-center text-sm">
                                No completed matches yet.
                            </p>
                        {:else}
                            <ul class="flex flex-col gap-3">
                                {#each overall.recentMatches as match (match.id)}
                                    <li class="bg-muted/30 flex flex-col gap-1.5 rounded-lg border p-3 text-sm">
                                        <div class="flex items-center justify-between gap-2">
                                            <div class="flex items-center gap-2">
                                                <Badge variant="outline">{match.gameLabel}</Badge>
                                                <span class="text-muted-foreground font-mono text-xs">
                                                    {match.roomCode}
                                                </span>
                                            </div>
                                            <span class="text-muted-foreground text-xs">
                                                {formatShortDateTime(match.endedAt)}
                                            </span>
                                        </div>
                                        <div class="flex flex-wrap items-center justify-between gap-2">
                                            {#if match.winnerId && match.winnerUsername}
                                                <span class="text-xs">
                                                    Winner:
                                                    <Link
                                                        href={`/players/${match.winnerId}`}
                                                        class="text-foreground hover:text-primary font-semibold underline-offset-4 hover:underline"
                                                    >
                                                        {match.winnerUsername}
                                                    </Link>
                                                </span>
                                            {:else}
                                                <span class="text-muted-foreground text-xs">No winner</span>
                                            {/if}
                                            <span class="text-muted-foreground text-xs">
                                                {match.playerCount} {match.playerCount === 1 ? 'player' : 'players'}
                                            </span>
                                        </div>
                                    </li>
                                {/each}
                            </ul>
                        {/if}
                    </CardContent>
                </Card>
            </section>
        {:else if tab === 'wordy' && wordy}
            <section class="grid grid-cols-2 gap-3 sm:grid-cols-4">
                <Card class="gap-1 py-4">
                    <CardHeader class="px-4 pb-0">
                        <CardDescription>Wordy Matches</CardDescription>
                    </CardHeader>
                    <CardContent class="px-4">
                        <p class="text-2xl font-semibold tabular-nums">{wordy.summary.totalMatches}</p>
                    </CardContent>
                </Card>
                <Card class="gap-1 py-4">
                    <CardHeader class="px-4 pb-0">
                        <CardDescription>Valid Submissions</CardDescription>
                    </CardHeader>
                    <CardContent class="px-4">
                        <p class="text-2xl font-semibold tabular-nums">
                            {wordy.summary.totalValidSubmissions}
                            <span class="text-muted-foreground text-sm font-normal">
                                / {wordy.summary.totalSubmissions}
                            </span>
                        </p>
                    </CardContent>
                </Card>
                <Card class="gap-1 py-4">
                    <CardHeader class="px-4 pb-0">
                        <CardDescription>Avg Valid Length</CardDescription>
                    </CardHeader>
                    <CardContent class="px-4">
                        <p class="text-2xl font-semibold tabular-nums">
                            {wordy.summary.avgValidWordLength.toFixed(1)}
                            <span class="text-muted-foreground text-sm font-normal">letters</span>
                        </p>
                    </CardContent>
                </Card>
                <Card class="gap-1 py-4">
                    <CardHeader class="px-4 pb-0">
                        <CardDescription>Valid Accuracy</CardDescription>
                    </CardHeader>
                    <CardContent class="px-4">
                        <p class="text-2xl font-semibold tabular-nums">
                            {wordy.summary.validAccuracyPct.toFixed(1)}%
                        </p>
                    </CardContent>
                </Card>
            </section>

            <section class="grid gap-6 lg:grid-cols-5">
                <Card class="gap-4 py-5 lg:col-span-3">
                    <CardHeader class="px-5">
                        <CardTitle class="flex items-center gap-2 text-lg">
                            <Medal class="size-4 text-emerald-600 dark:text-emerald-400" aria-hidden="true" />
                            Wordy Leaderboard
                        </CardTitle>
                        <CardDescription>
                            Match wins, round wins, average valid word length, and submission accuracy.
                        </CardDescription>
                    </CardHeader>
                    <CardContent class="px-5">
                        {#if wordy.leaderboard.length === 0}
                            <p class="text-muted-foreground rounded-lg border border-dashed py-8 text-center text-sm">
                                No completed Wordy matches recorded for this period yet.
                            </p>
                        {:else}
                            <div class="overflow-x-auto">
                                <table class="w-full text-sm">
                                    <thead>
                                        <tr class="text-muted-foreground border-b text-left text-xs uppercase">
                                            <th class="pr-3 pb-2 font-medium">#</th>
                                            <th class="pr-3 pb-2 font-medium">Player</th>
                                            <th class="px-2 pb-2 text-right font-medium">Matches Won</th>
                                            <th class="px-2 pb-2 text-right font-medium">Round Wins</th>
                                            <th class="px-2 pb-2 text-right font-medium">Avg Len</th>
                                            <th class="pb-2 pl-2 text-right font-medium">Accuracy</th>
                                        </tr>
                                    </thead>
                                    <tbody class="divide-y">
                                        {#each wordy.leaderboard as row (row.playerId)}
                                            <tr class="hover:bg-muted/50 transition-colors">
                                                <td class="py-2.5 pr-3">
                                                    <span
                                                        class={`inline-flex size-7 items-center justify-center rounded-full border text-xs font-semibold tabular-nums ${rankBadgeClasses(row.rank)}`}
                                                    >
                                                        {row.rank}
                                                    </span>
                                                </td>
                                                <td class="py-2.5 pr-3 font-medium">
                                                    <Link
                                                        href={`/players/${row.playerId}`}
                                                        class="hover:text-primary underline-offset-4 hover:underline"
                                                    >
                                                        {row.username}
                                                    </Link>
                                                </td>
                                                <td class="px-2 py-2.5 text-right font-semibold tabular-nums">
                                                    {row.matchWins}
                                                    <span class="text-muted-foreground text-xs font-normal">
                                                        /{row.matchesPlayed}
                                                    </span>
                                                </td>
                                                <td class="px-2 py-2.5 text-right tabular-nums">{row.roundWins}</td>
                                                <td class="px-2 py-2.5 text-right tabular-nums">
                                                    {row.avgValidWordLength.toFixed(1)}
                                                </td>
                                                <td class="py-2.5 pl-2 text-right tabular-nums">
                                                    {row.validAccuracyPct.toFixed(1)}%
                                                </td>
                                            </tr>
                                        {/each}
                                    </tbody>
                                </table>
                            </div>
                        {/if}
                    </CardContent>
                </Card>

                <Card class="gap-4 py-5 lg:col-span-2">
                    <CardHeader class="px-5">
                        <CardTitle class="flex items-center gap-2 text-lg">
                            <Sparkles class="size-4 text-amber-500" aria-hidden="true" />
                            Top 5 Longest Valid Words
                        </CardTitle>
                        <CardDescription>Deduplicated per player and word.</CardDescription>
                    </CardHeader>
                    <CardContent class="px-5">
                        {#if wordy.topLongestWords.length === 0}
                            <p class="text-muted-foreground rounded-lg border border-dashed py-8 text-center text-sm">
                                No valid Wordy submissions recorded yet.
                            </p>
                        {:else}
                            <ol class="flex flex-col gap-2.5">
                                {#each wordy.topLongestWords as entry (entry.rank)}
                                    <li class="bg-muted/30 flex items-center justify-between gap-3 rounded-lg border p-3">
                                        <div class="flex min-w-0 items-center gap-2.5">
                                            <span
                                                class={`inline-flex size-7 shrink-0 items-center justify-center rounded-full border text-xs font-semibold tabular-nums ${rankBadgeClasses(entry.rank)}`}
                                            >
                                                {entry.rank}
                                            </span>
                                            <div class="flex min-w-0 flex-col">
                                                <span class="truncate font-mono text-sm font-semibold tracking-wide uppercase">
                                                    {entry.word}
                                                </span>
                                                <span class="text-muted-foreground truncate text-xs">
                                                    <Link
                                                        href={`/players/${entry.playerId}`}
                                                        class="hover:text-primary underline-offset-4 hover:underline"
                                                    >
                                                        {entry.username}
                                                    </Link>
                                                    · {formatShortDate(entry.achievedAt)}
                                                </span>
                                            </div>
                                        </div>
                                        <Badge variant="secondary" class="shrink-0 tabular-nums">
                                            {entry.length} letters
                                        </Badge>
                                    </li>
                                {/each}
                            </ol>
                        {/if}
                    </CardContent>
                </Card>
            </section>
        {:else if tab === 'pusoy_dos' && pusoyDos}
            <section class="grid grid-cols-1 gap-3 sm:grid-cols-3">
                <Card class="gap-1 py-4">
                    <CardHeader class="px-4 pb-0">
                        <CardDescription>Pusoy Dos Matches</CardDescription>
                    </CardHeader>
                    <CardContent class="px-4">
                        <p class="text-2xl font-semibold tabular-nums">{pusoyDos.summary.totalMatches}</p>
                    </CardContent>
                </Card>
                <Card class="gap-1 py-4">
                    <CardHeader class="px-4 pb-0">
                        <CardDescription>5-Card Hands Played</CardDescription>
                    </CardHeader>
                    <CardContent class="px-4">
                        <p class="text-2xl font-semibold tabular-nums">{pusoyDos.summary.totalFiveCardHands}</p>
                    </CardContent>
                </Card>
                <Card class="gap-1 py-4">
                    <CardHeader class="px-4 pb-0">
                        <CardDescription>Avg Cards Left on Loss</CardDescription>
                    </CardHeader>
                    <CardContent class="px-4">
                        <p class="text-2xl font-semibold tabular-nums">
                            {pusoyDos.summary.avgCardsRemainingOnLoss.toFixed(1)}
                            <span class="text-muted-foreground text-sm font-normal">cards</span>
                        </p>
                    </CardContent>
                </Card>
            </section>

            <section class="grid gap-6 lg:grid-cols-5">
                <Card class="gap-4 py-5 lg:col-span-3">
                    <CardHeader class="px-5">
                        <CardTitle class="flex items-center gap-2 text-lg">
                            <Club class="size-4 text-emerald-600 dark:text-emerald-400" aria-hidden="true" />
                            Pusoy Dos Leaderboard
                        </CardTitle>
                        <CardDescription>
                            Ranked by match wins, win rate, and fewest average cards remaining on losses.
                        </CardDescription>
                    </CardHeader>
                    <CardContent class="px-5">
                        {#if pusoyDos.leaderboard.length === 0}
                            <p class="text-muted-foreground rounded-lg border border-dashed py-8 text-center text-sm">
                                No completed Pusoy Dos matches recorded for this period yet.
                            </p>
                        {:else}
                            <div class="overflow-x-auto">
                                <table class="w-full text-sm">
                                    <thead>
                                        <tr class="text-muted-foreground border-b text-left text-xs uppercase">
                                            <th class="pr-3 pb-2 font-medium">#</th>
                                            <th class="pr-3 pb-2 font-medium">Player</th>
                                            <th class="px-2 pb-2 text-right font-medium">Wins</th>
                                            <th class="px-2 pb-2 text-right font-medium">Win Rate</th>
                                            <th class="pb-2 pl-2 text-right font-medium">Avg Left (Loss)</th>
                                        </tr>
                                    </thead>
                                    <tbody class="divide-y">
                                        {#each pusoyDos.leaderboard as row (row.playerId)}
                                            <tr class="hover:bg-muted/50 transition-colors">
                                                <td class="py-2.5 pr-3">
                                                    <span
                                                        class={`inline-flex size-7 items-center justify-center rounded-full border text-xs font-semibold tabular-nums ${rankBadgeClasses(row.rank)}`}
                                                    >
                                                        {row.rank}
                                                    </span>
                                                </td>
                                                <td class="py-2.5 pr-3 font-medium">
                                                    <Link
                                                        href={`/players/${row.playerId}`}
                                                        class="hover:text-primary underline-offset-4 hover:underline"
                                                    >
                                                        {row.username}
                                                    </Link>
                                                </td>
                                                <td class="px-2 py-2.5 text-right font-semibold tabular-nums">
                                                    {row.wins}
                                                    <span class="text-muted-foreground text-xs font-normal">
                                                        /{row.matchesPlayed}
                                                    </span>
                                                </td>
                                                <td class="px-2 py-2.5 text-right tabular-nums">
                                                    {row.winRate.toFixed(1)}%
                                                </td>
                                                <td class="py-2.5 pl-2 text-right tabular-nums">
                                                    {row.avgCardsRemainingOnLoss.toFixed(1)}
                                                </td>
                                            </tr>
                                        {/each}
                                    </tbody>
                                </table>
                            </div>
                        {/if}
                    </CardContent>
                </Card>

                <Card class="gap-4 py-5 lg:col-span-2">
                    <CardHeader class="px-5">
                        <CardTitle class="flex items-center gap-2 text-lg">
                            <Sparkles class="size-4 text-amber-500" aria-hidden="true" />
                            Top 5 Best Hands Played
                        </CardTitle>
                        <CardDescription>Highest-ranking 5-card combos across completed matches.</CardDescription>
                    </CardHeader>
                    <CardContent class="px-5">
                        {#if pusoyDos.topBestHands.length === 0}
                            <p class="text-muted-foreground rounded-lg border border-dashed py-8 text-center text-sm">
                                No 5-card hands recorded yet.
                            </p>
                        {:else}
                            <ol class="flex flex-col gap-3">
                                {#each pusoyDos.topBestHands as hand (hand.id)}
                                    <li class="bg-muted/30 flex flex-col gap-2 rounded-lg border p-3">
                                        <div class="flex items-center justify-between gap-2">
                                            <div class="flex min-w-0 items-center gap-2">
                                                <span
                                                    class={`inline-flex size-6 shrink-0 items-center justify-center rounded-full border text-xs font-semibold tabular-nums ${rankBadgeClasses(hand.rank)}`}
                                                >
                                                    {hand.rank}
                                                </span>
                                                <Badge variant="secondary">{hand.categoryLabel}</Badge>
                                            </div>
                                            <span class="text-muted-foreground truncate text-xs">
                                                <Link
                                                    href={`/players/${hand.playerId}`}
                                                    class="text-foreground hover:text-primary font-medium underline-offset-4 hover:underline"
                                                >
                                                    {hand.username}
                                                </Link>
                                                · {formatShortDate(hand.achievedAt)}
                                            </span>
                                        </div>
                                        <div class="flex flex-nowrap items-center gap-1 overflow-x-auto py-0.5">
                                            {#each hand.cards as card (cardKey(card))}
                                                <PlayingCard {card} size="sm" class="w-10 sm:w-11" />
                                            {/each}
                                        </div>
                                    </li>
                                {/each}
                            </ol>
                        {/if}
                    </CardContent>
                </Card>
            </section>
        {:else if tab === 'tongits'}
            <Card class="border-dashed py-12 text-center">
                <CardContent class="flex flex-col items-center gap-3 px-6">
                    <span class="bg-secondary text-secondary-foreground flex size-12 items-center justify-center rounded-full">
                        <Layers class="size-6" aria-hidden="true" />
                    </span>
                    <div class="flex flex-col gap-1">
                        <h2 class="text-lg font-medium">Tongits stats coming soon</h2>
                        <p class="text-muted-foreground text-sm">
                            {tongits ? 'Tongits data loaded.' : 'Tongits wins, burns, streaks, fastest Tongits, and best melds will plug into this tab next.'}
                        </p>
                    </div>
                </CardContent>
            </Card>
        {/if}
    </div>
</AppLayout>
