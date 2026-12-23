<script lang="ts">
    import { Form, Link } from '@inertiajs/svelte';
    import { ArrowLeft, UserPlus } from '@lucide/svelte';
    import { Button } from '@/components/ui/button';
    import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
    import { Input } from '@/components/ui/input';
    import { Label } from '@/components/ui/label';
    import AppLayout from '@/layouts/AppLayout.svelte';
</script>

<AppLayout title="Admin · New Player">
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
                <div class="bg-secondary text-secondary-foreground mb-1 flex size-10 items-center justify-center rounded-lg">
                    <UserPlus class="size-5" aria-hidden="true" />
                </div>
                <CardTitle class="font-serif text-3xl">Create player</CardTitle>
                <CardDescription>
                    Add a new local player profile and assign their platform role.
                </CardDescription>
            </CardHeader>

            <CardContent>
                <Form
                    action="/admin/players"
                    method="post"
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
                                autocomplete="off"
                                autocapitalize="none"
                                spellcheck="false"
                                placeholder="e.g. player_one"
                                required
                                aria-invalid={errors.username ? 'true' : undefined}
                            />
                            <p class="text-muted-foreground text-xs">
                                3–24 characters: letters, numbers, dashes, or underscores. Saved in lowercase.
                            </p>
                            {#if errors.username}
                                <p class="text-destructive text-sm" role="alert">{errors.username}</p>
                            {/if}
                        </div>

                        <div class="flex flex-col gap-2">
                            <Label for="password">Password</Label>
                            <Input
                                id="password"
                                name="password"
                                type="password"
                                autocomplete="new-password"
                                required
                                aria-invalid={errors.password ? 'true' : undefined}
                            />
                            {#if errors.password}
                                <p class="text-destructive text-sm" role="alert">{errors.password}</p>
                            {/if}
                        </div>

                        <div class="flex flex-col gap-2">
                            <Label for="role">Role</Label>
                            <select
                                id="role"
                                name="role"
                                class="border-input bg-background ring-offset-background focus-visible:ring-ring flex h-9 w-full rounded-md border px-3 py-1 text-sm shadow-xs outline-none focus-visible:ring-2"
                            >
                                <option value="player">Player</option>
                                <option value="admin">Admin</option>
                            </select>
                            {#if errors.role}
                                <p class="text-destructive text-sm" role="alert">{errors.role}</p>
                            {/if}
                        </div>

                        <Button type="submit" class="mt-2 w-full" disabled={processing}>
                            {processing ? 'Creating player...' : 'Create player'}
                        </Button>
                    {/snippet}
                </Form>
            </CardContent>
        </Card>
    </div>
</AppLayout>
