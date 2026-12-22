<script lang="ts">
    import { Form, Link } from '@inertiajs/svelte';
    import { UserPlus } from '@lucide/svelte';
    import { Button } from '@/components/ui/button';
    import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
    import { Input } from '@/components/ui/input';
    import { Label } from '@/components/ui/label';
    import AppLayout from '@/layouts/AppLayout.svelte';
</script>

<AppLayout title="Create player profile">
    <div class="flex min-h-[60vh] items-center justify-center">
        <Card class="w-full max-w-md">
            <CardHeader class="gap-2">
                <div class="bg-secondary text-secondary-foreground mb-1 flex size-10 items-center justify-center rounded-lg">
                    <UserPlus class="size-5" aria-hidden="true" />
                </div>
                <CardTitle class="font-serif text-3xl">Join the table</CardTitle>
                <CardDescription>
                    Create a local player profile with just a username and password. No email needed.
                </CardDescription>
            </CardHeader>

            <CardContent>
                <Form
                    action="/register"
                    method="post"
                    resetOnError={['password', 'password_confirmation']}
                    class="flex flex-col gap-4"
                >
                    {#snippet children({ errors, processing })}
                        <div class="flex flex-col gap-2">
                            <Label for="username">Username</Label>
                            <Input
                                id="username"
                                name="username"
                                type="text"
                                autocomplete="username"
                                autocapitalize="none"
                                spellcheck="false"
                                placeholder="e.g. alice_1"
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
                            <Label for="password_confirmation">Confirm password</Label>
                            <Input
                                id="password_confirmation"
                                name="password_confirmation"
                                type="password"
                                autocomplete="new-password"
                                required
                                aria-invalid={errors.password_confirmation ? 'true' : undefined}
                            />
                            {#if errors.password_confirmation}
                                <p class="text-destructive text-sm" role="alert">{errors.password_confirmation}</p>
                            {/if}
                        </div>

                        <Button type="submit" class="mt-2 w-full" disabled={processing}>
                            {processing ? 'Creating profile...' : 'Create player profile'}
                        </Button>
                    {/snippet}
                </Form>
            </CardContent>

            <CardFooter class="justify-center text-sm">
                <span class="text-muted-foreground">
                    Already have a profile?
                    <Link href="/login" class="text-primary font-medium underline-offset-4 hover:underline">
                        Log in
                    </Link>
                </span>
            </CardFooter>
        </Card>
    </div>
</AppLayout>
