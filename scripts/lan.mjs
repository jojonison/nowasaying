import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const WEB_HOST = '0.0.0.0';
const WEB_PORT = process.env.LAN_PORT ?? '8000';
const REVERB_HOST = '0.0.0.0';
const REVERB_PORT = process.env.REVERB_SERVER_PORT ?? '8080';

function detectLanAddresses() {
    const interfaces = os.networkInterfaces();
    const addresses = [];

    for (const entries of Object.values(interfaces)) {
        for (const entry of entries ?? []) {
            if (entry.family === 'IPv4' && !entry.internal) {
                addresses.push(entry.address);
            }
        }
    }

    return [...new Set(addresses)];
}

function readEnvFile(filePath) {
    if (!fs.existsSync(filePath)) {
        return {};
    }

    const values = {};
    for (const line of fs.readFileSync(filePath, 'utf8').split(/\r?\n/)) {
        const trimmed = line.trim();
        if (!trimmed || trimmed.startsWith('#')) continue;
        const eqIndex = trimmed.indexOf('=');
        if (eqIndex <= 0) continue;
        const key = trimmed.slice(0, eqIndex).trim();
        let value = trimmed.slice(eqIndex + 1).trim();
        if ((value.startsWith('"') && value.endsWith('"')) || (value.startsWith("'") && value.endsWith("'"))) {
            value = value.slice(1, -1);
        }
        values[key] = value;
    }
    return values;
}

function runOrExit(command, args, label) {
    console.log(`\n[lan] ${label}...`);
    const result = spawnSync(command, args, { stdio: 'inherit', env: process.env });
    if (result.status !== 0) {
        process.exit(result.status ?? 1);
    }
}

function resolveServerBinary() {
    const targetDir = process.env.CARGO_TARGET_DIR || path.join(process.cwd(), 'target');
    const binaryName = process.platform === 'win32' ? 'nowasaying.exe' : 'nowasaying';
    return path.join(targetDir, 'debug', binaryName);
}

function assertReverbConfigured() {
    const env = { ...readEnvFile(path.join(process.cwd(), '.env')), ...process.env };
    const missing = ['REVERB_APP_ID', 'REVERB_APP_KEY', 'REVERB_APP_SECRET'].filter((key) => !env[key]?.trim());

    if (missing.length > 0) {
        console.error(`[lan] Missing required Reverb credentials in .env or environment: ${missing.join(', ')}.`);
        process.exit(1);
    }
}

assertReverbConfigured();
runOrExit('npm', ['run', 'build'], 'Building production frontend assets');
runOrExit('cargo', ['build'], 'Building server binary');

const binary = resolveServerBinary();
const children = [];
let shuttingDown = false;

function shutdown(exitCode = 0) {
    if (shuttingDown) return;
    shuttingDown = true;

    for (const child of children) {
        if (!child.killed && child.exitCode === null) {
            child.kill('SIGTERM');
        }
    }

    const forceTimer = setTimeout(() => {
        for (const child of children) {
            if (!child.killed && child.exitCode === null) {
                child.kill('SIGKILL');
            }
        }
        process.exit(exitCode);
    }, 5000);
    forceTimer.unref();

    let remaining = children.filter((child) => child.exitCode === null).length;
    if (remaining === 0) {
        clearTimeout(forceTimer);
        process.exit(exitCode);
    }

    for (const child of children) {
        if (child.exitCode === null) {
            child.once('exit', () => {
                remaining -= 1;
                if (remaining === 0) {
                    clearTimeout(forceTimer);
                    process.exit(exitCode);
                }
            });
        }
    }
}

function startChild(name, args) {
    const child = spawn(binary, args, { stdio: 'inherit', env: process.env });
    children.push(child);
    child.once('error', (error) => {
        console.error(`[lan] Failed to start ${name}: ${error.message}`);
        shutdown(1);
    });
    child.once('exit', (code, signal) => {
        if (!shuttingDown) {
            console.error(`[lan] ${name} exited unexpectedly (${signal ?? code ?? 'unknown'}).`);
            shutdown(code ?? 1);
        }
    });
    return child;
}

process.on('SIGINT', () => shutdown(0));
process.on('SIGTERM', () => shutdown(0));

startChild('reverb', ['reverb:start', `--host=${REVERB_HOST}`, `--port=${REVERB_PORT}`]);
startChild('web', ['serve', `--host=${WEB_HOST}`, `--port=${WEB_PORT}`]);

const lanAddresses = detectLanAddresses();
console.log('\n[lan] Nowasaying is starting on your LAN:');
console.log(`  Local:  http://localhost:${WEB_PORT}`);
if (lanAddresses.length > 0) {
    for (const ip of lanAddresses) {
        console.log(`  LAN:    http://${ip}:${WEB_PORT}  (Reverb: ws://${ip}:${REVERB_PORT})`);
    }
} else {
    console.log('  LAN:    No external IPv4 interface detected.');
}
console.log('  Press Ctrl+C to stop both servers.\n');
