<script lang="ts">
    import { Link } from '@inertiajs/svelte';
    import { AlertCircle, ArrowLeft } from '@lucide/svelte';
    import { buttonVariants } from '@/components/ui/button';
    import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
    import AppLayout from '@/layouts/AppLayout.svelte';

    interface Props {
        error: {
            status: number;
            message: string;
        };
    }

    let { error }: Props = $props();
</script>

<AppLayout title={`${error.status} Error`}>
    <div class="flex min-h-[55vh] items-center justify-center">
        <Card class="w-full max-w-md text-center">
            <CardHeader class="items-center gap-3">
                <span
                    class="bg-destructive/10 text-destructive flex size-12 items-center justify-center rounded-full"
                >
                    <AlertCircle class="size-6" aria-hidden="true" />
                </span>
                <CardTitle class="font-serif text-4xl">{error.status}</CardTitle>
                <CardDescription class="text-base">{error.message}</CardDescription>
            </CardHeader>
            <CardContent class="flex justify-center">
                <Link href="/" class={buttonVariants({ variant: 'default' })}>
                    <ArrowLeft class="size-4" aria-hidden="true" />
                    Back to home
                </Link>
            </CardContent>
        </Card>
    </div>
</AppLayout>
