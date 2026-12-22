import { type VariantProps, tv } from 'tailwind-variants';

export const badgeVariants = tv({
    base: 'inline-flex w-fit shrink-0 items-center justify-center gap-1 overflow-hidden rounded-full border px-2.5 py-0.5 text-xs font-medium whitespace-nowrap transition-[color,box-shadow] [&>svg]:pointer-events-none [&>svg]:size-3',
    variants: {
        variant: {
            default: 'border-transparent bg-primary text-primary-foreground',
            secondary: 'border-transparent bg-secondary text-secondary-foreground',
            destructive: 'border-transparent bg-destructive text-destructive-foreground',
            outline: 'text-foreground border-border',
        },
    },
    defaultVariants: {
        variant: 'default',
    },
});

export type BadgeVariant = VariantProps<typeof badgeVariants>['variant'];
