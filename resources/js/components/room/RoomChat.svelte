<script lang="ts">
    import { ChevronDown, ChevronUp, MessageSquare, Send } from '@lucide/svelte';
    import { tick } from 'svelte';
    import { Badge } from '@/components/ui/badge';
    import { Button } from '@/components/ui/button';
    import { Card, CardContent } from '@/components/ui/card';
    import { Input } from '@/components/ui/input';
    import type { RoomMessageSummary } from '@/types';

    const MAX_MESSAGE_LENGTH = 500;

    interface Props {
        roomCode: string;
        messages: RoomMessageSummary[];
        currentPlayerId: number | null;
        onMessageSent: (message: RoomMessageSummary) => void;
    }

    let { roomCode, messages, currentPlayerId, onMessageSent }: Props = $props();

    let open = $state(false);
    let unreadCount = $state(0);
    let draft = $state('');
    let sending = $state(false);
    let errorMessage = $state<string | null>(null);
    let listEl = $state<HTMLDivElement | null>(null);

    let initializedRoomCode: string | null = null;
    let lastSeenId = 0;

    const panelId = $derived(`room-chat-panel-${roomCode}`);
    const draftLength = $derived(draft.length);
    const showCharCount = $derived(draftLength >= 400);

    function formatTime(iso: string): string {
        const date = new Date(iso);
        if (Number.isNaN(date.getTime())) {
            return '';
        }
        return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    }

    async function scrollToBottom() {
        await tick();
        if (listEl) {
            listEl.scrollTop = listEl.scrollHeight;
        }
    }

    function readCsrfHeaders(): Record<string, string> {
        if (typeof document === 'undefined') {
            return {};
        }
        const xsrfMatch = document.cookie.match(/(?:^|;\s*)XSRF-TOKEN=([^;]+)/);
        if (xsrfMatch?.[1]) {
            return { 'X-XSRF-TOKEN': decodeURIComponent(xsrfMatch[1]) };
        }
        const meta = document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]');
        if (meta?.content) {
            return { 'X-CSRF-TOKEN': meta.content };
        }
        return {};
    }

    $effect(() => {
        const currentCode = roomCode;
        const list = messages;
        const isOpen = open;
        const latestId = list.length > 0 ? list[list.length - 1].id : 0;

        if (initializedRoomCode !== currentCode) {
            initializedRoomCode = currentCode;
            lastSeenId = latestId;
            unreadCount = 0;
            return;
        }

        if (isOpen) {
            if (unreadCount !== 0) {
                unreadCount = 0;
            }
            if (latestId > lastSeenId) {
                lastSeenId = latestId;
                void scrollToBottom();
            }
            return;
        }

        if (latestId > lastSeenId) {
            const incoming = list.filter(
                (msg) => msg.id > lastSeenId && msg.playerId !== currentPlayerId,
            );
            lastSeenId = latestId;
            if (incoming.length > 0) {
                unreadCount += incoming.length;
            }
        }
    });

    async function toggleOpen() {
        open = !open;
        if (open) {
            unreadCount = 0;
            lastSeenId = messages.length > 0 ? messages[messages.length - 1].id : lastSeenId;
            await scrollToBottom();
        }
    }

    async function handleSubmit(event: SubmitEvent) {
        event.preventDefault();
        errorMessage = null;

        const trimmed = draft.trim();
        if (!trimmed) {
            errorMessage = 'Please enter a message.';
            return;
        }
        if (trimmed.length > MAX_MESSAGE_LENGTH) {
            errorMessage = `Messages must be ${MAX_MESSAGE_LENGTH} characters or fewer.`;
            return;
        }

        sending = true;
        try {
            const response = await fetch(`/rooms/${roomCode}/messages`, {
                method: 'POST',
                headers: {
                    Accept: 'application/json',
                    'Content-Type': 'application/json',
                    ...readCsrfHeaders(),
                },
                body: JSON.stringify({ body: trimmed }),
            });

            if (!response.ok) {
                let message = 'Could not send message. Please try again.';
                try {
                    const payload = (await response.json()) as {
                        message?: string;
                        errors?: Record<string, string[]>;
                    };
                    message =
                        payload.errors?.body?.[0] ?? payload.message ?? message;
                } catch {
                    // Keep fallback error message if response body is not JSON.
                }
                errorMessage = message;
                return;
            }

            const data = (await response.json()) as { message: RoomMessageSummary };
            draft = '';
            onMessageSent(data.message);
            await scrollToBottom();
        } catch {
            errorMessage = 'Network error. Check your connection and try again.';
        } finally {
            sending = false;
        }
    }
</script>

<Card class="overflow-hidden py-0">
    <button
        type="button"
        class="hover:bg-muted/50 focus-visible:ring-ring flex w-full items-center justify-between gap-2 px-5 py-4 text-left transition-colors outline-none focus-visible:ring-2"
        onclick={toggleOpen}
        aria-expanded={open}
        aria-controls={panelId}
    >
        <div class="flex min-w-0 items-center gap-2">
            <MessageSquare class="text-muted-foreground size-4 shrink-0" aria-hidden="true" />
            <span class="text-base font-semibold">Room Chat</span>
            {#if unreadCount > 0 && !open}
                <Badge variant="default" class="px-2 py-0 text-xs tabular-nums" aria-label={`${unreadCount} unread messages`}>
                    {unreadCount}
                </Badge>
            {/if}
        </div>
        {#if open}
            <ChevronUp class="text-muted-foreground size-4 shrink-0" aria-hidden="true" />
        {:else}
            <ChevronDown class="text-muted-foreground size-4 shrink-0" aria-hidden="true" />
        {/if}
    </button>

    {#if open}
        <CardContent id={panelId} class="border-border flex flex-col gap-3 border-t px-4 py-4">
            <div
                bind:this={listEl}
                class="flex max-h-72 min-h-36 flex-col gap-2.5 overflow-y-auto pr-1"
                aria-live="polite"
                aria-label="Room chat messages"
            >
                {#if messages.length === 0}
                    <p class="text-muted-foreground my-auto py-6 text-center text-xs">
                        No messages yet. Say hello to the room.
                    </p>
                {:else}
                    {#each messages as message (message.id)}
                        <div
                            class="flex flex-col gap-0.5 rounded-lg px-3 py-2 text-sm {message.playerId ===
                            currentPlayerId
                                ? 'bg-primary/10 self-end text-right'
                                : 'bg-muted/60 self-start'}"
                            style="max-width: 90%;"
                        >
                            <div
                                class="text-muted-foreground flex items-center gap-2 text-[11px] {message.playerId ===
                                currentPlayerId
                                    ? 'justify-end'
                                    : ''}"
                            >
                                <span class="text-foreground font-medium">
                                    {message.playerId === currentPlayerId ? 'You' : message.username}
                                </span>
                                <span class="tabular-nums">{formatTime(message.createdAt)}</span>
                            </div>
                            <p class="wrap-break-word whitespace-pre-wrap">{message.body}</p>
                        </div>
                    {/each}
                {/if}
            </div>

            <form class="flex flex-col gap-2" onsubmit={handleSubmit} novalidate>
                <div class="flex items-center gap-2">
                    <Input
                        type="text"
                        bind:value={draft}
                        placeholder="Say something..."
                        aria-label="Chat message"
                        aria-invalid={errorMessage ? 'true' : undefined}
                        disabled={sending}
                        autocomplete="off"
                    />
                    <Button
                        type="submit"
                        size="icon"
                        disabled={sending}
                        aria-label="Send message"
                        title="Send message"
                    >
                        <Send class="size-4" aria-hidden="true" />
                    </Button>
                </div>

                {#if errorMessage || showCharCount}
                    <div class="flex items-center justify-between gap-2 text-xs">
                        {#if errorMessage}
                            <p class="text-destructive" role="alert">{errorMessage}</p>
                        {:else}
                            <span></span>
                        {/if}
                        {#if showCharCount}
                            <span
                                class={draftLength > MAX_MESSAGE_LENGTH
                                    ? 'text-destructive font-medium tabular-nums'
                                    : 'text-muted-foreground tabular-nums'}
                            >
                                {draftLength}/{MAX_MESSAGE_LENGTH}
                            </span>
                        {/if}
                    </div>
                {/if}
            </form>
        </CardContent>
    {/if}
</Card>
