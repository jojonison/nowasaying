import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/svelte';
import { echo } from '@inertiajs/svelte/echo';
import { setupEcho } from '@/lib/echo';

const echoReady = setupEcho();

void createInertiaApp({
    serverHead: true,
    ...(echoReady ? { live: echo() } : {}),
    progress: {
        color: '#2c5e44',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
