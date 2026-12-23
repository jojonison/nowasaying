<script lang="ts">
    import { Form, Link, router } from '@inertiajs/svelte';
    import { Ban, CheckCircle2, Pencil, Search, Shield, UserPlus, Users } from '@lucide/svelte';
    import { Badge } from '@/components/ui/badge';
    import { Button, buttonVariants } from '@/components/ui/button';
    import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
    import { Input } from '@/components/ui/input';
    import AppLayout from '@/layouts/AppLayout.svelte';
    import type {
        AdminPlayerFilters,
        AdminPlayerRow,
        AdminPlayersSummary,
        AdminRoleFilter,
        AdminStatusFilter,
        Paginated,
    } from '@/types';

    interface Props {
        filters: AdminPlayerFilters;
        summary: AdminPlayersSummary;
        players: Paginated<AdminPlayerRow>;
    }

    let { filters, summary, players }: Props = $props();

    let search = $state('');
    let banningPlayerId = $state<number | null>(null);

    $effect(() => {
        search = filters.search ?? '';
    });

    function applyFilters(next: Partial<AdminPlayerFilters>) {
        router.get(
            '/admin/players',
            {
                search: (next.search !== undefined ? next.search : search) || undefined,
                role: next.role ?? filters.role,
                status: next.status ?? filters.status,
            },
            { preserveState: true, preserveScroll: true },
        );
    }

    function handleSearchSubmit(event: SubmitEvent) {
        event.preventDefault();
        applyFilters({ search });
    }

    function formatShortDate(iso: string): string {
        const parsed = new Date(iso);
        if (Number.isNaN(parsed.getTime())) {
            return iso;
        }
        return parsed.toLocaleDateString(undefined, {
            year: 'numeric',
            month: 'short',
            day: 'numeric',
        });
    }

    const roleOptions: { value: AdminRoleFilter; label: string }[] = [
        { value: 'all', label: 'All Roles' },
        { value: 'player', label: 'Player' },
        { value: 'admin', label: 'Admin' },
    ];

    const statusOptions: { value: AdminStatusFilter; label: string }[] = [
        { value: 'all', label: 'All Statuses' },
        { value: 'active', label: 'Active' },
        { value: 'banned', label: 'Banned' },
    ];
</script>

<AppLayout title="Admin · Players">
    <div class="flex flex-col gap-6">
        <div class="flex flex-col justify-between gap-4 sm:flex-row sm:items-end">
            <div class="flex flex-col gap-1">
                <Badge variant="secondary" class="w-fit text-[11px]">
                    <Shield class="mr-1 size-3" aria-hidden="true" />
                    Platform Administration
                </Badge>
                <h1 class="font-serif text-3xl tracking-tight sm:text-4xl">Players</h1>
                <p class="text-muted-foreground text-sm">
                    Create, edit, promote, and ban local player profiles while preserving match history.
                </p>
            </div>

            <Link href="/admin/players/create" class={buttonVariants({ variant: 'default' })}>
                <UserPlus class="size-4" aria-hidden="true" />
                New Player
            </Link>
        </div>

        <section class="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <Card class="gap-1 py-4">
                <CardHeader class="px-4 pb-0">
                    <CardDescription>Total Players</CardDescription>
                </CardHeader>
                <CardContent class="px-4">
                    <p class="text-2xl font-semibold tabular-nums">{summary.totalCount}</p>
                </CardContent>
            </Card>
            <Card class="gap-1 py-4">
                <CardHeader class="px-4 pb-0">
                    <CardDescription>Admins</CardDescription>
                </CardHeader>
                <CardContent class="px-4">
                    <p class="text-2xl font-semibold tabular-nums">{summary.adminCount}</p>
                </CardContent>
            </Card>
            <Card class="gap-1 py-4">
                <CardHeader class="px-4 pb-0">
                    <CardDescription>Banned</CardDescription>
                </CardHeader>
                <CardContent class="px-4">
                    <p class="text-2xl font-semibold tabular-nums">{summary.bannedCount}</p>
                </CardContent>
            </Card>
        </section>

        <Card class="gap-4 py-5">
            <CardHeader class="px-5">
                <CardTitle class="flex items-center gap-2 text-lg">
                    <Users class="size-4 text-emerald-600 dark:text-emerald-400" aria-hidden="true" />
                    Player Directory
                </CardTitle>
                <CardDescription>
                    Showing {players.data.length} of {players.total} matching players.
                </CardDescription>
            </CardHeader>

            <CardContent class="flex flex-col gap-4 px-5">
                <div class="flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between">
                    <form onsubmit={handleSearchSubmit} class="flex w-full max-w-sm items-center gap-2">
                        <div class="relative flex-1">
                            <Search
                                class="text-muted-foreground pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2"
                                aria-hidden="true"
                            />
                            <Input
                                bind:value={search}
                                type="search"
                                placeholder="Search username..."
                                class="pl-9"
                                aria-label="Search username"
                            />
                        </div>
                        <Button type="submit" variant="secondary" size="sm">Search</Button>
                    </form>

                    <div class="flex flex-wrap items-center gap-2">
                        <div
                            role="group"
                            aria-label="Filter by role"
                            class="bg-muted inline-flex items-center rounded-lg border p-1"
                        >
                            {#each roleOptions as option (option.value)}
                                <Button
                                    variant={filters.role === option.value ? 'default' : 'ghost'}
                                    size="sm"
                                    onclick={() => applyFilters({ role: option.value })}
                                    aria-pressed={filters.role === option.value}
                                >
                                    {option.label}
                                </Button>
                            {/each}
                        </div>

                        <div
                            role="group"
                            aria-label="Filter by status"
                            class="bg-muted inline-flex items-center rounded-lg border p-1"
                        >
                            {#each statusOptions as option (option.value)}
                                <Button
                                    variant={filters.status === option.value ? 'default' : 'ghost'}
                                    size="sm"
                                    onclick={() => applyFilters({ status: option.value })}
                                    aria-pressed={filters.status === option.value}
                                >
                                    {option.label}
                                </Button>
                            {/each}
                        </div>
                    </div>
                </div>

                {#if players.data.length === 0}
                    <p class="text-muted-foreground rounded-lg border border-dashed py-10 text-center text-sm">
                        No players match the current filters.
                    </p>
                {:else}
                    <ul class="flex flex-col gap-3">
                        {#each players.data as row (row.id)}
                            <li class="bg-muted/30 flex flex-col gap-3 rounded-lg border p-4">
                                <div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
                                    <div class="flex flex-col gap-1">
                                        <div class="flex flex-wrap items-center gap-2">
                                            <Link
                                                href={`/players/${row.id}`}
                                                class="text-base font-semibold underline-offset-4 hover:underline"
                                            >
                                                {row.username}
                                            </Link>
                                            {#if row.isSelf}
                                                <Badge variant="outline" class="text-[11px]">You</Badge>
                                            {/if}
                                            <Badge variant={row.role === 'admin' ? 'default' : 'secondary'}>
                                                {row.roleLabel}
                                            </Badge>
                                            {#if row.isBanned}
                                                <Badge variant="destructive">Banned</Badge>
                                            {:else}
                                                <Badge variant="outline" class="text-emerald-600 dark:text-emerald-400">
                                                    Active
                                                </Badge>
                                            {/if}
                                        </div>
                                        <div class="text-muted-foreground flex flex-wrap items-center gap-3 text-xs">
                                            <span>Joined {formatShortDate(row.createdAt)}</span>
                                            {#if row.isBanned && row.bannedAt}
                                                <span>Banned {formatShortDate(row.bannedAt)}</span>
                                            {/if}
                                            {#if row.banReason}
                                                <span class="text-destructive">Reason: {row.banReason}</span>
                                            {/if}
                                        </div>
                                    </div>

                                    <div class="flex flex-wrap items-center gap-2">
                                        <Link
                                            href={`/admin/players/${row.id}/edit`}
                                            class={buttonVariants({ variant: 'outline', size: 'sm' })}
                                        >
                                            <Pencil class="size-3.5" aria-hidden="true" />
                                            Edit
                                        </Link>

                                        {#if row.isBanned}
                                            <Form action={`/admin/players/${row.id}/ban`} method="delete">
                                                {#snippet children({ processing })}
                                                    <Button type="submit" variant="secondary" size="sm" disabled={processing}>
                                                        <CheckCircle2 class="size-3.5" aria-hidden="true" />
                                                        {processing ? 'Unbanning...' : 'Unban'}
                                                    </Button>
                                                {/snippet}
                                            </Form>
                                        {:else}
                                            <Button
                                                variant="destructive"
                                                size="sm"
                                                disabled={!row.canBan}
                                                onclick={() =>
                                                    (banningPlayerId = banningPlayerId === row.id ? null : row.id)}
                                                title={row.canBan
                                                    ? 'Ban player'
                                                    : row.isSelf
                                                      ? 'You cannot ban your own account'
                                                      : 'Cannot ban the last active admin'}
                                            >
                                                <Ban class="size-3.5" aria-hidden="true" />
                                                Ban
                                            </Button>
                                        {/if}
                                    </div>
                                </div>

                                {#if banningPlayerId === row.id && row.canBan}
                                    <Form
                                        action={`/admin/players/${row.id}/ban`}
                                        method="post"
                                        onSuccess={() => (banningPlayerId = null)}
                                        class="bg-background flex flex-col gap-2 rounded-md border p-3 sm:flex-row sm:items-center"
                                    >
                                        {#snippet children({ errors, processing })}
                                            <div class="flex-1">
                                                <Input
                                                    name="reason"
                                                    type="text"
                                                    maxlength={255}
                                                    placeholder="Optional ban reason..."
                                                    aria-label="Ban reason"
                                                />
                                                {#if errors.reason}
                                                    <p class="text-destructive mt-1 text-xs" role="alert">
                                                        {errors.reason}
                                                    </p>
                                                {/if}
                                            </div>
                                            <div class="flex items-center gap-2">
                                                <Button type="submit" variant="destructive" size="sm" disabled={processing}>
                                                    {processing ? 'Banning...' : 'Confirm Ban'}
                                                </Button>
                                                <Button
                                                    type="button"
                                                    variant="ghost"
                                                    size="sm"
                                                    onclick={() => (banningPlayerId = null)}
                                                >
                                                    Cancel
                                                </Button>
                                            </div>
                                        {/snippet}
                                    </Form>
                                {/if}
                            </li>
                        {/each}
                    </ul>
                {/if}

                {#if players.last_page > 1}
                    <div class="flex items-center justify-between border-t pt-4 text-sm">
                        <span class="text-muted-foreground">
                            Page {players.current_page} of {players.last_page}
                        </span>
                        <div class="flex items-center gap-2">
                            {#if players.prev_page_url}
                                <Link
                                    href={players.prev_page_url}
                                    class={buttonVariants({ variant: 'outline', size: 'sm' })}
                                >
                                    Previous
                                </Link>
                            {/if}
                            {#if players.next_page_url}
                                <Link
                                    href={players.next_page_url}
                                    class={buttonVariants({ variant: 'outline', size: 'sm' })}
                                >
                                    Next
                                </Link>
                            {/if}
                        </div>
                    </div>
                {/if}
            </CardContent>
        </Card>
    </div>
</AppLayout>
