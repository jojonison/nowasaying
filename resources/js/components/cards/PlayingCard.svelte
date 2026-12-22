<script lang="ts">
    import { cardLabel, isRedSuit, type CardSize, type PlayingCardData } from './types';

    interface Props {
        card: PlayingCardData;
        size?: CardSize;
        selected?: boolean;
        disabled?: boolean;
        interactive?: boolean;
        highlighted?: boolean;
        class?: string;
        onclick?: () => void;
    }

    let {
        card,
        size = 'md',
        selected = false,
        disabled = false,
        interactive = false,
        highlighted = false,
        class: className = '',
        onclick,
    }: Props = $props();

    const sizeClasses: Record<CardSize, string> = {
        sm: 'w-11 sm:w-12',
        md: 'w-15 sm:w-[70px] md:w-[76px]',
        lg: 'w-20 sm:w-22',
    };

    const ink = $derived(isRedSuit(card.suit) ? '#b91c1c' : '#18181b');
    const accent = $derived(isRedSuit(card.suit) ? '#dc2626' : '#27272a');
    const isCourt = $derived(card.rank === 'J' || card.rank === 'Q' || card.rank === 'K');
    const isAce = $derived(card.rank === 'A');
    const rankText = $derived(card.rank);
    const rankFontSize = $derived(card.rank === '10' ? '15.5' : '18');

    const pipCoords: Record<string, Array<[number, number, boolean]>> = {
        '2': [
            [50, 34, false],
            [50, 106, true],
        ],
        '3': [
            [50, 34, false],
            [50, 70, false],
            [50, 106, true],
        ],
        '4': [
            [33, 35, false],
            [67, 35, false],
            [33, 105, true],
            [67, 105, true],
        ],
        '5': [
            [33, 35, false],
            [67, 35, false],
            [50, 70, false],
            [33, 105, true],
            [67, 105, true],
        ],
        '6': [
            [33, 35, false],
            [67, 35, false],
            [33, 70, false],
            [67, 70, false],
            [33, 105, true],
            [67, 105, true],
        ],
        '7': [
            [33, 35, false],
            [67, 35, false],
            [50, 52, false],
            [33, 70, false],
            [67, 70, false],
            [33, 105, true],
            [67, 105, true],
        ],
        '8': [
            [33, 35, false],
            [67, 35, false],
            [50, 52, false],
            [33, 70, false],
            [67, 70, false],
            [50, 88, true],
            [33, 105, true],
            [67, 105, true],
        ],
        '9': [
            [33, 32, false],
            [67, 32, false],
            [33, 57, false],
            [67, 57, false],
            [50, 70, false],
            [33, 83, true],
            [67, 83, true],
            [33, 108, true],
            [67, 108, true],
        ],
        '10': [
            [33, 32, false],
            [67, 32, false],
            [50, 46, false],
            [33, 58, false],
            [67, 58, false],
            [33, 82, true],
            [67, 82, true],
            [50, 94, true],
            [33, 108, true],
            [67, 108, true],
        ],
    };

    const pips = $derived(pipCoords[card.rank] ?? []);

    function suitPath(suit: PlayingCardData['suit']): string {
        if (suit === 'H') {
            return 'M0,4 C-4,-2 -10,-4 -10,2 C-10,7 -4,11 0,14 C4,11 10,7 10,2 C10,-4 4,-2 0,4 Z';
        }
        if (suit === 'D') {
            return 'M0,-12 L9,0 L0,12 L-9,0 Z';
        }
        if (suit === 'S') {
            return 'M0,-12 C-4,-6 -10,-1 -10,4 C-10,8 -6,10 -3,9 C-1.5,8.5 -1,7.5 -0.8,6.5 L-2.8,12 L2.8,12 L0.8,6.5 C1,7.5 1.5,8.5 3,9 C6,10 10,8 10,4 C10,-1 4,-6 0,-12 Z';
        }
        return 'M0,-11 C-3.6,-11 -6,-8.4 -6,-5 C-6,-3.6 -5.5,-2.3 -4.6,-1.3 C-7.7,-1.5 -10,0.8 -10,3.8 C-10,6.8 -7.5,9 -4.5,9 C-2.6,9 -1.2,8 -0.8,6.7 L-2.6,12 L2.6,12 L0.8,6.7 C1.2,8 2.6,9 4.5,9 C7.5,9 10,6.8 10,3.8 C10,0.8 7.7,-1.5 4.6,-1.3 C5.5,-2.3 6,-3.6 6,-5 C6,-8.4 3.6,-11 0,-11 Z';
    }

    const activePath = $derived(suitPath(card.suit));

    function pipTransform(x: number, y: number, flip: boolean, scale: number): string {
        return flip
            ? `translate(${x}, ${y}) rotate(180) scale(${scale})`
            : `translate(${x}, ${y}) scale(${scale})`;
    }
</script>

{#snippet cardSvg()}
    <svg
        viewBox="0 0 100 140"
        class="block h-auto w-full select-none"
        role="img"
        aria-label={cardLabel(card)}
    >
        <rect
            x="1.5"
            y="1.5"
            width="97"
            height="137"
            rx="9"
            ry="9"
            fill="#fffdf8"
            stroke={selected ? '#f59e0b' : highlighted ? '#059669' : '#d6d3d1'}
            stroke-width={selected || highlighted ? '3' : '1.5'}
        />

        <!-- Top-left corner index -->
        <text
            x="12"
            y="24"
            text-anchor="middle"
            fill={ink}
            font-family="ui-sans-serif, system-ui, sans-serif"
            font-size={rankFontSize}
            font-weight="800"
            letter-spacing="-0.5"
        >
            {rankText}
        </text>
        <path d={activePath} fill={ink} transform="translate(12, 37) scale(0.58)" />

        <!-- Bottom-right corner index -->
        <g transform="rotate(180 50 70)">
            <text
                x="12"
                y="24"
                text-anchor="middle"
                fill={ink}
                font-family="ui-sans-serif, system-ui, sans-serif"
                font-size={rankFontSize}
                font-weight="800"
                letter-spacing="-0.5"
            >
                {rankText}
            </text>
            <path d={activePath} fill={ink} transform="translate(12, 37) scale(0.58)" />
        </g>

        {#if isAce}
            <circle cx="50" cy="70" r="26" fill="none" stroke={accent} stroke-opacity="0.14" stroke-width="1.5" />
            <path d={activePath} fill={ink} transform="translate(50, 70) scale(2.15)" />
        {:else if isCourt}
            <rect
                x="24"
                y="24"
                width="52"
                height="92"
                rx="6"
                fill={isRedSuit(card.suit) ? '#fef2f2' : '#f4f4f5'}
                stroke="#b45309"
                stroke-opacity="0.45"
                stroke-width="1.2"
            />
            <path d="M35,51 L41,42 L50,49 L59,42 L65,51 Z" fill="#b45309" opacity="0.85" />
            <text
                x="50"
                y="82"
                text-anchor="middle"
                fill={ink}
                font-family="Georgia, serif"
                font-size="38"
                font-weight="700"
            >
                {rankText}
            </text>
            <path d={activePath} fill={ink} transform="translate(50, 99) scale(0.82)" />
        {:else}
            {#each pips as [px, py, flip], i (i)}
                <path
                    d={activePath}
                    fill={ink}
                    transform={pipTransform(px, py, flip, card.rank === '10' ? 0.72 : 0.8)}
                />
            {/each}
        {/if}
    </svg>
{/snippet}

{#if interactive}
    <button
        type="button"
        {disabled}
        aria-pressed={selected}
        aria-label={`${cardLabel(card)}${selected ? ', selected' : ''}${highlighted ? ', required opening card' : ''}`}
        {onclick}
        class="group relative shrink-0 rounded-[9px] bg-transparent p-0 transition-transform duration-150 ease-out focus-visible:ring-2 focus-visible:ring-amber-400 focus-visible:ring-offset-2 focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-55 {sizeClasses[
            size
        ]} {selected
            ? '-translate-y-4 shadow-xl ring-2 ring-amber-400'
            : 'shadow-md hover:-translate-y-2 hover:shadow-lg'} {className}"
    >
        {@render cardSvg()}
        {#if highlighted}
            <span
                class="pointer-events-none absolute -top-2 left-1/2 -translate-x-1/2 rounded-full bg-emerald-600 px-1.5 py-0.5 text-[9px] leading-none font-bold tracking-wide text-white uppercase shadow"
            >
                Lead
            </span>
        {/if}
    </button>
{:else}
    <div
        class="relative shrink-0 rounded-[9px] shadow-md {sizeClasses[size]} {highlighted
            ? 'ring-2 ring-emerald-500'
            : ''} {className}"
    >
        {@render cardSvg()}
    </div>
{/if}
