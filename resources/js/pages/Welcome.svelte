<script lang="ts">
    import { Link, page } from '@inertiajs/svelte';
    import { Club, Layers, Smartphone, Type, Users, Wifi } from '@lucide/svelte';
    import { Badge } from '@/components/ui/badge';
    import { buttonVariants } from '@/components/ui/button';
    import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
    import AppLayout from '@/layouts/AppLayout.svelte';
    import type { AuthProps } from '@/types';

    interface Props {
        laravelVersion: string;
    }

    let { laravelVersion }: Props = $props();

    const auth = $derived((page.props.auth as AuthProps | undefined) ?? { player: null });
    const player = $derived(auth.player);

    const games = [
        {
            name: 'Wordy',
            players: '2+ Players',
            tagline: 'Sprint against the clock to forge the longest valid word from a shared letter rack.',
            icon: Type,
        },
        {
            name: 'Pusoy Dos',
            players: '2–4 Players',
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

<AppLayout title="LAN Party Game Platform">
    <div class="flex flex-col gap-8">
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

                {#if player}
                    <p class="pt-1 text-sm font-medium text-white">
                        Signed in as <span class="underline decoration-white/40 underline-offset-4">{player.username}</span>. Ready for the next game night.
                    </p>
                {:else}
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
                {/if}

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
