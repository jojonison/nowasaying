<script lang="ts">
    import { Form, Link } from '@inertiajs/svelte';
    import { ArrowLeft, Ban, CheckCircle2, Pencil } from '@lucide/svelte';
    import { Badge } from '@/components/ui/badge';
    import { Button } from '@/components/ui/button';
    import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
    import { Input } from '@/components/ui/input';
    import { Label } from '@/components/ui/label';
    import AppLayout from '@/layouts/AppLayout.svelte';
    import type { AdminPlayerRow } from '@/types';

    interface Props {
        target: AdminPlayerRow;
    }

    let { target }: Props = $props();
</script>

<AppLayout title={`Admin · Edit ${target.username}`}>
    <div class="mx-auto flex w-full max-w-xl flex-col gap-6">
        <Link
            href="/admin/players"
            class="text-muted-foreground hover:text-foreground inline-flex w-fit items-center gap-1.5 text-sm transition-colors"
        >
            <ArrowLeft class="size-4" aria-hidden="true" />
            Back to Players
        </Link>

        <Card>
            <CardHeader class="gap-2">
                <div class="flex items-center justify-between gap-2">
                    <div class="bg-secondary text-secondary-foreground flex size-10 items-center justify-center rounded-lg">
                        <Pencil class="size-5" aria-hidden="true" />
                    </div>
                    <div class="flex items-center gap-2">
                        {#if target.isSelf}
                            <Badge variant="outline">You</Badge>
                        {/if}
                        {#if target.isBanned}
                            <Badge variant="destructive">Banned</Badge>
                        {/if}
                    </div>
                </div>
                <CardTitle class="font-serif text-3xl">Edit {target.username}</CardTitle>
                <CardDescription>
                    Update profile details, role, or reset password. Resetting another player's password signs them out.
                </CardDescription>
            </CardHeader>

            <CardContent>
                <Form
                    action={`/admin/players/${target.id}`}
                    method="patch"
                    resetOnError={['password']}
                    class="flex flex-col gap-4"
                >
                    {#snippet children({ errors, processing })}
                        <div class="flex flex-col gap-2">
                            <Label for="username">Username</Label>
                            <Input
                                id="username"
                                name="username"
                                type="text"
                                value={target.username}
                                autocomplete="off"
                                autocapitalize="none"
                                spellcheck="false"
                                required
                                aria-invalid={errors.username ? 'true' : undefined}
                            />
                            {#if errors.username}
                                <p class="text-destructive text-sm" role="alert">{errors.username}</p>
                            {/if}
                        </div>

                        <div class="flex flex-col gap-2">
                            <Label for="role">Role</Label>
                            {#if !target.canDemote && target.role === 'admin'}
                                <input type="hidden" name="role" value={target.role} />
                                <select
                                    id="role"
                                    disabled
                                    value={target.role}
                                    class="border-input bg-muted text-muted-foreground flex h-9 w-full cursor-not-allowed rounded-md border px-3 py-1 text-sm shadow-xs"
                                >
                                    <option value="player">Player</option>
                                    <option value="admin">Admin</option>
                                </select>
                                <p class="text-muted-foreground text-xs">
                                    {target.isSelf
                                        ? 'You cannot demote your own account.'
                                        : 'You cannot demote the last active admin.'}
                                </p>
                            {:else}
                                <select
                                    id="role"
                                    name="role"
                                    value={target.role}
                                    class="border-input bg-background ring-offset-background focus-visible:ring-ring flex h-9 w-full rounded-md border px-3 py-1 text-sm shadow-xs outline-none focus-visible:ring-2"
                                >
                                    <option value="player">Player</option>
                                    <option value="admin">Admin</option>
                                </select>
                            {/if}
                            {#if errors.role}
                                <p class="text-destructive text-sm" role="alert">{errors.role}</p>
                            {/if}
                        </div>

                        <div class="flex flex-col gap-2">
                            <Label for="password">New password (optional)</Label>
                            <Input
                                id="password"
                                name="password"
                                type="password"
                                autocomplete="new-password"
                                placeholder="Leave blank to keep current password"
                                aria-invalid={errors.password ? 'true' : undefined}
                            />
                            {#if errors.password}
                                <p class="text-destructive text-sm" role="alert">{errors.password}</p>
                            {/if}
                        </div>

                        <Button type="submit" class="mt-2 w-full" disabled={processing}>
                            {processing ? 'Saving changes...' : 'Save changes'}
                        </Button>
                    {/snippet}
                </Form>
            </CardContent>
        </Card>

        <Card>
            <CardHeader>
                <CardTitle class="text-lg">Moderation</CardTitle>
                <CardDescription>
                    Banning suspends access to the platform and open rooms while preserving match history and stats.
                </CardDescription>
            </CardHeader>
            <CardContent>
                {#if target.isBanned}
                    <div class="flex flex-col gap-3">
                        <p class="text-muted-foreground text-sm">
                            {target.banReason ? `Ban reason: ${target.banReason}` : 'This player is currently banned.'}
                        </p>
                        <Form action={`/admin/players/${target.id}/ban`} method="delete">
                            {#snippet children({ processing })}
                                <Button type="submit" variant="secondary" disabled={processing}>
                                    <CheckCircle2 class="size-4" aria-hidden="true" />
                                    {processing ? 'Unbanning...' : 'Unban player'}
                                </Button>
                            {/snippet}
                        </Form>
                    </div>
                {:else}
                    <Form
                        action={`/admin/players/${target.id}/ban`}
                        method="post"
                        class="flex flex-col gap-3"
                    >
                        {#snippet children({ errors, processing })}
                            <div class="flex flex-col gap-2">
                                <Label for="reason">Ban reason (optional)</Label>
                                <Input
                                    id="reason"
                                    name="reason"
                                    type="text"
                                    maxlength={255}
                                    disabled={!target.canBan}
                                    placeholder="e.g. Disrupting rooms"
                                />
                                {#if errors.reason}
                                    <p class="text-destructive text-sm" role="alert">{errors.reason}</p>
                                {/if}
                            </div>
                            {#if !target.canBan}
                                <p class="text-muted-foreground text-xs">
                                    {target.isSelf
                                        ? 'You cannot ban your own account.'
                                        : 'You cannot ban the last active admin.'}
                                </p>
                            {/if}
                            <Button
                                type="submit"
                                variant="destructive"
                                class="w-fit"
                                disabled={!target.canBan || processing}
                            >
                                <Ban class="size-4" aria-hidden="true" />
                                {processing ? 'Banning...' : 'Ban player'}
                            </Button>
                        {/snippet}
                    </Form>
                {/if}
            </CardContent>
        </Card>
    </div>
</AppLayout>
