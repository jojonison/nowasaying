<script lang="ts">
    import { Form, Link } from '@inertiajs/svelte';
    import { LogIn } from '@lucide/svelte';
    import { Button } from '@/components/ui/button';
    import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
    import { Input } from '@/components/ui/input';
    import { Label } from '@/components/ui/label';
    import AppLayout from '@/layouts/AppLayout.svelte';
</script>

<AppLayout title="Log in">
    <div class="flex min-h-[60vh] items-center justify-center">
        <Card class="w-full max-w-md">
            <CardHeader class="gap-2">
                <div class="bg-secondary text-secondary-foreground mb-1 flex size-10 items-center justify-center rounded-lg">
                    <LogIn class="size-5" aria-hidden="true" />
                </div>
                <CardTitle class="font-serif text-3xl">Welcome back</CardTitle>
                <CardDescription>
                    Sign in with your player username and password to pick up your stats on this device.
                </CardDescription>
            </CardHeader>

            <CardContent>
                <Form
                    action="/login"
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
                                autocomplete="username"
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
                            <Label for="password">Password</Label>
                            <Input
                                id="password"
                                name="password"
                                type="password"
                                autocomplete="current-password"
                                required
                                aria-invalid={errors.password ? 'true' : undefined}
                            />
                            {#if errors.password}
                                <p class="text-destructive text-sm" role="alert">{errors.password}</p>
                            {/if}
                        </div>

                        <label class="flex items-center gap-2 text-sm select-none">
                            <input
                                type="checkbox"
                                name="remember"
                                value="1"
                                class="border-input accent-primary size-4 rounded border"
                            />
                            <span class="text-muted-foreground">Remember this device</span>
                        </label>

                        <Button type="submit" class="mt-2 w-full" disabled={processing}>
                            {processing ? 'Logging in...' : 'Log in'}
                        </Button>
                    {/snippet}
                </Form>
            </CardContent>

            <CardFooter class="justify-center text-sm">
                <span class="text-muted-foreground">
                    New to the table?
                    <Link href="/register" class="text-primary font-medium underline-offset-4 hover:underline">
                        Create a player profile
                    </Link>
                </span>
            </CardFooter>
        </Card>
    </div>
</AppLayout>
