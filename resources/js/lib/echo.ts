import { configureEcho } from '@laravel/echo-svelte';

export interface ReverbEnv {
    VITE_REVERB_APP_KEY?: string;
    VITE_REVERB_HOST?: string;
    VITE_REVERB_PORT?: string;
    VITE_REVERB_SCHEME?: string;
}

export interface EchoLocationLike {
    hostname: string;
    protocol: string;
}

export interface ReverbEchoConfig {
    broadcaster: 'reverb';
    namespace: false;
    key: string;
    wsHost: string;
    wsPort: number;
    wssPort: number;
    forceTLS: boolean;
    enabledTransports: ['ws', 'wss'];
}

export function buildEchoConfig(env: ReverbEnv, loc?: EchoLocationLike): ReverbEchoConfig {
    const scheme = (env.VITE_REVERB_SCHEME || loc?.protocol.replace(':', '') || 'http').toLowerCase();
    const forceTLS = scheme === 'https';
    const parsedPort = Number(env.VITE_REVERB_PORT);
    const port = Number.isFinite(parsedPort) && parsedPort > 0 ? parsedPort : forceTLS ? 443 : 8080;
    const wsHost = loc?.hostname || env.VITE_REVERB_HOST || 'localhost';

    return {
        broadcaster: 'reverb',
        namespace: false,
        key: env.VITE_REVERB_APP_KEY || '',
        wsHost,
        wsPort: port,
        wssPort: port,
        forceTLS,
        enabledTransports: ['ws', 'wss'],
    };
}

let configured = false;

export function setupEcho(): boolean {
    if (configured || typeof window === 'undefined') {
        return configured;
    }

    const config = buildEchoConfig(
        {
            VITE_REVERB_APP_KEY: import.meta.env.VITE_REVERB_APP_KEY,
            VITE_REVERB_HOST: import.meta.env.VITE_REVERB_HOST,
            VITE_REVERB_PORT: import.meta.env.VITE_REVERB_PORT,
            VITE_REVERB_SCHEME: import.meta.env.VITE_REVERB_SCHEME,
        },
        window.location,
    );

    if (!config.key) {
        return false;
    }

    configureEcho(config);
    configured = true;
    return true;
}
