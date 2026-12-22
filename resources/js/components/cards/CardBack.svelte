<script lang="ts">
    import type { CardSize } from './types';

    interface Props {
        size?: CardSize;
        count?: number;
        class?: string;
    }

    let { size = 'sm', count, class: className = '' }: Props = $props();

    const sizeClasses: Record<CardSize, string> = {
        sm: 'w-9 sm:w-10',
        md: 'w-14 sm:w-16',
        lg: 'w-20 sm:w-22',
    };
</script>

<div class="relative inline-block shrink-0 {sizeClasses[size]} {className}">
    <svg
        viewBox="0 0 100 140"
        class="block h-auto w-full rounded-[9px] shadow-md select-none"
        aria-hidden="true"
    >
        <defs>
            <pattern id="card-back-lattice" width="12" height="12" patternUnits="userSpaceOnUse">
                <path d="M6,0 L12,6 L6,12 L0,6 Z" fill="none" stroke="#d4af37" stroke-opacity="0.28" stroke-width="0.9" />
            </pattern>
        </defs>
        <rect x="1.5" y="1.5" width="97" height="137" rx="9" fill="#fffdf8" stroke="#d6d3d1" stroke-width="1.5" />
        <rect x="7" y="7" width="86" height="126" rx="6" fill="#14533c" />
        <rect x="11" y="11" width="78" height="118" rx="4" fill="url(#card-back-lattice)" stroke="#d4af37" stroke-opacity="0.55" stroke-width="1.2" />
        <circle cx="50" cy="70" r="19" fill="#0f3f2e" stroke="#d4af37" stroke-width="1.5" />
        <path d="M50,56 L60,70 L50,84 L40,70 Z" fill="#d4af37" opacity="0.9" />
        <circle cx="50" cy="70" r="3.5" fill="#0f3f2e" />
    </svg>
    {#if count !== undefined}
        <span
            class="absolute -right-1.5 -bottom-1.5 flex min-w-5 items-center justify-center rounded-full border border-white/80 bg-zinc-900 px-1 py-0.5 text-[10px] leading-none font-bold text-white shadow"
        >
            {count}
        </span>
    {/if}
</div>
