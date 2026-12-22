<script lang="ts">
    import type { HTMLInputAttributes } from 'svelte/elements';
    import { cn, type WithElementRef } from '@/lib/utils';

    type Props = WithElementRef<HTMLInputAttributes>;

    let {
        ref = $bindable(null),
        value = $bindable(),
        type = 'text',
        class: className,
        ...restProps
    }: Props = $props();
</script>

<input
    bind:this={ref}
    bind:value
    {type}
    data-slot="input"
    class={cn(
        'border-input bg-background placeholder:text-muted-foreground selection:bg-primary selection:text-primary-foreground flex h-9 w-full min-w-0 rounded-md border px-3 py-1 text-base shadow-xs transition-[color,box-shadow] outline-none disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-50 md:text-sm',
        'focus-visible:border-ring focus-visible:ring-ring/50 focus-visible:ring-[3px]',
        'aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40 aria-invalid:border-destructive',
        className,
    )}
    {...restProps}
/>
