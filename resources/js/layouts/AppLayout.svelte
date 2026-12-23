<script lang="ts">
    import { Link, page } from '@inertiajs/svelte';
    import { LogOut, Shield, Spade, Trophy, User, Volume2, VolumeX, Wifi } from '@lucide/svelte';
    import type { Snippet } from 'svelte';
    import { Button, buttonVariants } from '@/components/ui/button';
    import { Separator } from '@/components/ui/separator';
    import { isMuted, playTurnChime, toggleMuted } from '@/lib/audio';
    import type { AuthProps } from '@/types';

    interface Props {
        title?: string;
        children: Snippet;
        headerActions?: Snippet;
    }

    let { title, children, headerActions }: Props = $props();

    let muted = $state(false);

    $effect(() => {
        muted = isMuted();
    });

    const appName = $derived(typeof page.props.name === 'string' ? page.props.name : 'Nowasaying');
    const auth = $derived((page.props.auth as AuthProps | undefined) ?? { player: null });
    const player = $derived(auth.player);
    const toast = $derived(typeof page.flash?.toast === 'string' ? page.flash.toast : null);
    const statusMessage = $derived(typeof page.props.status === 'string' ? page.props.status : null);

    function handleToggleMute() {
        const nextMuted = toggleMuted();
        muted = nextMuted;
        if (!nextMuted) {
            playTurnChime();
        }
    }
</script>

<svelte:head>
    <title>{title ? `${title} · ${appName}` : appName}</title>
</svelte:head>

<div class="bg-background text-foreground flex min-h-screen flex-col">
    <header class="bg-background/90 border-border sticky top-0 z-40 border-b backdrop-blur">
        <div class="mx-auto flex h-16 w-full max-w-6xl items-center justify-between gap-3 px-4 sm:px-6">
            <div class="flex min-w-0 items-center gap-3">
                <Link
                    href="/"
                    class="focus-visible:ring-ring inline-flex items-center gap-2.5 rounded-md outline-none focus-visible:ring-2"
                >
                    <span
                        class="bg-felt text-felt-foreground flex size-9 shrink-0 items-center justify-center rounded-lg shadow-xs"
                    >
                        <Spade class="size-5" aria-hidden="true" />
                    </span>
                    <span class="font-serif text-xl tracking-tight sm:text-2xl">{appName}</span>
                </Link>

                <span
                    class="text-muted-foreground hidden items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium sm:inline-flex"
                >
                    <Wifi class="size-3.5 text-emerald-600 dark:text-emerald-400" aria-hidden="true" />
                    LAN
                </span>
            </div>

            <div class="flex items-center gap-2 sm:gap-3">
                {#if headerActions}
                    {@render headerActions()}
                    <Separator orientation="vertical" class="h-5" />
                {/if}

                {#if player}
                    <div class="flex items-center gap-1.5 sm:gap-2">
                        <Link
                            href="/stats"
                            class={buttonVariants({ variant: 'ghost', size: 'sm' })}
                        >
                            <Trophy class="size-4" aria-hidden="true" />
                            <span class="hidden sm:inline">Stats</span>
                        </Link>
                        {#if player.role === 'admin'}
                            <Link
                                href="/admin/players"
                                class={buttonVariants({ variant: 'ghost', size: 'sm' })}
                            >
                                <Shield class="size-4" aria-hidden="true" />
                                <span class="hidden sm:inline">Admin</span>
                            </Link>
                        {/if}
                        <Link
                            href={`/players/${player.id}`}
                            class="bg-secondary text-secondary-foreground hover:bg-secondary/80 inline-flex max-w-36 items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium transition-colors sm:max-w-48 sm:text-sm"
                        >
                            <User class="size-3.5 shrink-0" aria-hidden="true" />
                            <span class="truncate">{player.username}</span>
                        </Link>
                        <Link
                            href="/logout"
                            method="post"
                            as="button"
                            class={buttonVariants({ variant: 'ghost', size: 'sm' })}
                        >
                            <LogOut class="size-4" aria-hidden="true" />
                            <span class="hidden sm:inline">Log out</span>
                        </Link>
                    </div>
                {:else}
                    <div class="flex items-center gap-1.5 sm:gap-2">
                        <Link href="/login" class={buttonVariants({ variant: 'ghost', size: 'sm' })}>
                            Log in
                        </Link>
                        <Link href="/register" class={buttonVariants({ variant: 'default', size: 'sm' })}>
                            Register
                        </Link>
                    </div>
                {/if}

                <Separator orientation="vertical" class="h-5" />

                <Button
                    variant="ghost"
                    size="icon"
                    onclick={handleToggleMute}
                    aria-pressed={muted}
                    aria-label={muted ? 'Unmute sound cues' : 'Mute sound cues'}
                    title={muted ? 'Sound cues muted' : 'Sound cues enabled'}
                >
                    {#if muted}
                        <VolumeX class="size-4.5" aria-hidden="true" />
                    {:else}
                        <Volume2 class="size-4.5" aria-hidden="true" />
                    {/if}
                </Button>
            </div>
        </div>
    </header>

    {#if toast || statusMessage}
        <div class="mx-auto w-full max-w-6xl px-4 pt-4 sm:px-6">
            <div
                role="status"
                class="bg-accent text-accent-foreground border-border rounded-lg border px-4 py-2.5 text-sm"
            >
                {toast ?? statusMessage}
            </div>
        </div>
    {/if}

    <main class="mx-auto w-full max-w-6xl grow px-4 py-6 sm:px-6 sm:py-10">
        {@render children()}
    </main>

    <Separator />

    <footer class="mx-auto flex w-full max-w-6xl flex-col items-center justify-between gap-2 px-4 py-5 text-xs sm:flex-row sm:px-6">
        <span class="text-muted-foreground">Local network party games for phones, tablets, and desktops.</span>
        <span class="text-muted-foreground">Wordy · Pusoy Dos · Tongits</span>
    </footer>
</div>
