<script lang="ts">
    import { Form, Link, page } from '@inertiajs/svelte';
    import {
        ArrowRight,
        Club,
        DoorOpen,
        Layers,
        Plus,
        Smartphone,
        Type,
        Users,
        Wifi,
    } from '@lucide/svelte';
    import { Badge } from '@/components/ui/badge';
    import { Button, buttonVariants } from '@/components/ui/button';
    import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
    import { Input } from '@/components/ui/input';
    import { Label } from '@/components/ui/label';
    import AppLayout from '@/layouts/AppLayout.svelte';
    import type { AuthProps, GameKind } from '@/types';

    interface RoomDirectoryEntry {
        id: number;
        code: string;
        hostUsername: string;
        playerCount: number;
        selectedGame: GameKind;
        selectedGameLabel: string;
        hasActiveMatch: boolean;
        activeMatchGame: GameKind | null;
        activeMatchGameLabel: string | null;
    }

    interface Props {
        laravelVersion: string;
        openRooms?: RoomDirectoryEntry[];
    }

    let { laravelVersion, openRooms = [] }: Props = $props();

    const auth = $derived((page.props.auth as AuthProps | undefined) ?? { player: null });
    const player = $derived(auth.player);

    const games = [
        {
            name: 'Wordy',
            players: '2–12 Players',
            tagline: 'Sprint against the clock to forge the longest valid word from a shared letter rack.',
            icon: Type,
        },
        {
            name: 'Pusoy Dos',
            players: '2–10 Players',
            tagline: 'Climb the trick ladder and shed your hand first with Filipino Big Two rules.',
            icon: Club,
        },
        {
            name: 'Tongits',
            players: '2–3 Players',
            tagline: 'Build melds, sapaw rivals, dodge the burn, and call Fight or Tongits.',
            icon: Layers,
        },
    ] as const;
</script>

<AppLayout title={player ? 'Rooms' : 'LAN Party Game Platform'}>
    <div class="flex flex-col gap-8">
        {#if player}
            <section class="flex flex-col gap-6">
                <div class="flex flex-col justify-between gap-4 sm:flex-row sm:items-end">
                    <div class="flex flex-col gap-1.5">
                        <Badge variant="secondary" class="w-fit gap-1.5">
                            <Wifi class="size-3.5 text-emerald-600 dark:text-emerald-400" aria-hidden="true" />
                            LAN Room Directory
                        </Badge>
                        <h1 class="font-serif text-3xl tracking-tight sm:text-4xl">
                            Pick a room, {player.username}.
                        </h1>
                        <p class="text-muted-foreground text-sm">
                            Join an open Room below, enter a friend&apos;s short code, or open a new room for the night.
                        </p>
                    </div>

                    <Form action="/rooms" method="post">
                        {#snippet children({ processing })}
                            <Button type="submit" disabled={processing} class="w-full sm:w-auto">
                                <Plus class="size-4" aria-hidden="true" />
                                {processing ? 'Creating...' : 'Create Room'}
                            </Button>
                        {/snippet}
                    </Form>
                </div>

                <Card class="py-5">
                    <CardContent class="px-5">
                        <Form
                            action="/rooms/join"
                            method="post"
                            class="flex flex-col gap-3 sm:flex-row sm:items-end"
                        >
                            {#snippet children({ errors, processing })}
                                <div class="flex grow flex-col gap-1.5">
                                    <Label for="join-code">Join by room code</Label>
                                    <Input
                                        id="join-code"
                                        name="code"
                                        type="text"
                                        placeholder="e.g. K7P4MX"
                                        maxlength={16}
                                        autocomplete="off"
                                        autocapitalize="characters"
                                        spellcheck="false"
                                        class="font-mono tracking-widest uppercase"
                                        aria-invalid={errors.code ? 'true' : undefined}
                                    />
                                    {#if errors.code}
                                        <p class="text-destructive text-sm" role="alert">{errors.code}</p>
                                    {/if}
                                </div>
                                <Button type="submit" variant="secondary" disabled={processing}>
                                    <DoorOpen class="size-4" aria-hidden="true" />
                                    {processing ? 'Joining...' : 'Join with code'}
                                </Button>
                            {/snippet}
                        </Form>
                    </CardContent>
                </Card>

                {#if openRooms.length === 0}
                    <Card class="border-dashed py-12 text-center">
                        <CardContent class="flex flex-col items-center gap-3 px-6">
                            <span
                                class="bg-secondary text-secondary-foreground flex size-12 items-center justify-center rounded-full"
                            >
                                <Users class="size-6" aria-hidden="true" />
                            </span>
                            <div class="flex flex-col gap-1">
                                <h2 class="text-lg font-medium">No open rooms yet</h2>
                                <p class="text-muted-foreground text-sm">
                                    Start the first room and share its code or QR on the couch.
                                </p>
                            </div>
                        </CardContent>
                    </Card>
                {:else}
                    <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                        {#each openRooms as room (room.id)}
                            <Card class="flex flex-col justify-between gap-4 py-5 transition-shadow hover:shadow-md">
                                <CardHeader class="gap-2 px-5">
                                    <div class="flex items-center justify-between gap-2">
                                        <span class="font-mono text-xl font-semibold tracking-widest">
                                            {room.code}
                                        </span>
                                        {#if room.hasActiveMatch}
                                            <Badge variant="default">
                                                In Match · {room.activeMatchGameLabel}
                                            </Badge>
                                        {:else}
                                            <Badge variant="secondary">Open · {room.selectedGameLabel}</Badge>
                                        {/if}
                                    </div>
                                    <CardDescription class="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
                                        <span>Host: <strong class="text-foreground">{room.hostUsername}</strong></span>
                                        <span class="inline-flex items-center gap-1">
                                            <Users class="size-3.5" aria-hidden="true" />
                                            {room.playerCount} {room.playerCount === 1 ? 'player' : 'players'}
                                        </span>
                                    </CardDescription>
                                </CardHeader>
                                <CardContent class="px-5">
                                    <Link
                                        href={`/rooms/${room.code}`}
                                        class={buttonVariants({
                                            variant: room.hasActiveMatch ? 'outline' : 'default',
                                            size: 'sm',
                                            class: 'w-full justify-between',
                                        })}
                                    >
                                        <span>{room.hasActiveMatch ? 'Watch as spectator' : 'Join room'}</span>
                                        <ArrowRight class="size-4" aria-hidden="true" />
                                    </Link>
                                </CardContent>
                            </Card>
                        {/each}
                    </div>
                {/if}
            </section>
        {:else}
            <section class="bg-felt text-felt-foreground relative overflow-hidden rounded-2xl border p-6 shadow-sm sm:p-10">
                <div class="relative z-10 flex max-w-2xl flex-col gap-4">
                    <Badge variant="secondary" class="w-fit gap-1.5 bg-white/15 text-white hover:bg-white/15">
                        <Wifi class="size-3.5" aria-hidden="true" />
                        Self-hosted on your LAN
                    </Badge>

                    <h1 class="font-serif text-4xl leading-tight tracking-tight sm:text-5xl">
                        Gather the table.<br />No cloud required.
                    </h1>

                    <p class="max-w-xl text-sm leading-relaxed text-white/85 sm:text-base">
                        Nowasaying brings your living room together for quick rounds of Wordy, Pusoy Dos, and Tongits
                        over local Wi-Fi. Every device gets live updates and keeps its own stats across game nights.
                    </p>

                    <div class="flex flex-wrap items-center gap-3 pt-1">
                        <Link
                            href="/register"
                            class={buttonVariants({ variant: 'secondary', size: 'default' })}
                        >
                            Create player profile
                        </Link>
                        <Link
                            href="/login"
                            class="inline-flex h-9 items-center justify-center rounded-md border border-white/30 px-4 text-sm font-medium text-white transition-colors hover:bg-white/10"
                        >
                            Log in
                        </Link>
                    </div>

                    <div class="flex flex-wrap items-center gap-4 pt-2 text-xs text-white/80 sm:text-sm">
                        <span class="inline-flex items-center gap-1.5">
                            <Users class="size-4" aria-hidden="true" />
                            Shared rooms &amp; spectators
                        </span>
                        <span class="inline-flex items-center gap-1.5">
                            <Smartphone class="size-4" aria-hidden="true" />
                            Desktop, tablet &amp; phone ready
                        </span>
                    </div>
                </div>
            </section>
        {/if}

        <section class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            {#each games as game (game.name)}
                <Card class="gap-3 py-5 transition-shadow hover:shadow-md">
                    <CardHeader class="px-5">
                        <div class="mb-2 flex items-center justify-between gap-2">
                            <span
                                class="bg-secondary text-secondary-foreground flex size-10 items-center justify-center rounded-lg"
                            >
                                <game.icon class="size-5" aria-hidden="true" />
                            </span>
                            <Badge variant="outline">{game.players}</Badge>
                        </div>
                        <CardTitle class="text-lg">{game.name}</CardTitle>
                    </CardHeader>
                    <CardContent class="px-5">
                        <CardDescription class="leading-relaxed">{game.tagline}</CardDescription>
                    </CardContent>
                </Card>
            {/each}
        </section>

        <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span class="text-muted-foreground">
                Real-time table updates powered by local Reverb WebSockets.
            </span>
            <Badge variant="secondary">Laravel Rust v{laravelVersion}</Badge>
        </div>
    </div>
</AppLayout>
