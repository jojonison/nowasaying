# Use Svelte 5 with Inertia and shadcn-svelte for the frontend

The frontend switches from `laravel-rust`'s pre-scaffolded React 19 starter to Svelte 5 with `@inertiajs/svelte`, `@laravel/echo-svelte`, Tailwind v4, `shadcn-svelte` (`bits-ui`), and `@lucide/svelte`. `laravel-rust` does not ship Livewire, and the project is an opportunity to explore Svelte 5 while keeping first-class Inertia v3 live-prop support and an accessible Tailwind v4 component library for lobbies, forms, and stats tables.

## Considered Options

- **Keep React 19 starter**: Zero migration cost and matches `laravel-rust`'s bundled docs 1:1, but misses the goal of exploring Svelte.
- **Svelte 5 with Skeleton or DaisyUI**: Viable Tailwind v4 alternatives, but `shadcn-svelte` gives owned, customizable components that blend cleanly with bespoke SVG card tables and Wordy letter racks.

## Consequences

- Replace the starter React pages and Vite plugin with `@sveltejs/vite-plugin-svelte` (Vite 8 compatible) and add `svelte-check` for `.svelte` typechecking alongside `vp check`.
- Translate React-flavored examples from `laravel-rust` docs and skills into Svelte 5 runes when implementing pages.
