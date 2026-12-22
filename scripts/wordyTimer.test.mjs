import assert from 'node:assert/strict';
import test from 'node:test';
import {
    adjustedServerNowMs,
    computeClockOffsetMs,
    nextSyncRetryAfterMs,
    shouldTriggerSync,
} from '../resources/js/lib/wordyTimer.ts';

void test('adjusts client clock ahead of host server back to server time', () => {
    const serverNowMs = 1_000_000;
    const clientNowMs = 1_000_600;
    const offset = computeClockOffsetMs(serverNowMs, clientNowMs);
    assert.equal(offset, -600);
    assert.equal(adjustedServerNowMs(clientNowMs + 200, offset), 1_000_200);
});

void test('adjusts client clock behind host server forward to server time', () => {
    const serverNowMs = 1_000_000;
    const clientNowMs = 999_400;
    const offset = computeClockOffsetMs(serverNowMs, clientNowMs);
    assert.equal(offset, 600);
    assert.equal(adjustedServerNowMs(clientNowMs + 200, offset), 1_000_200);
});

void test('shouldTriggerSync respects inFlight and retryAfterMs backoff', () => {
    assert.equal(
        shouldTriggerSync({
            effectiveNowMs: 11_200,
            targetMs: 11_150,
            clientNowMs: 20_000,
            retryAfterMs: 0,
            inFlight: false,
        }),
        true,
    );
    assert.equal(
        shouldTriggerSync({
            effectiveNowMs: 11_200,
            targetMs: 11_150,
            clientNowMs: 20_000,
            retryAfterMs: 0,
            inFlight: true,
        }),
        false,
    );
    assert.equal(
        shouldTriggerSync({
            effectiveNowMs: 11_200,
            targetMs: 11_150,
            clientNowMs: 20_000,
            retryAfterMs: 20_400,
            inFlight: false,
        }),
        false,
    );
    assert.equal(
        shouldTriggerSync({
            effectiveNowMs: 11_149,
            targetMs: 11_150,
            clientNowMs: 20_500,
            retryAfterMs: 20_400,
            inFlight: false,
        }),
        false,
    );
});

void test('nextSyncRetryAfterMs schedules future retry when server reports changed false', () => {
    assert.equal(nextSyncRetryAfterMs(50_000, 11_000, 10_600), 50_550);
    assert.equal(nextSyncRetryAfterMs(50_000, 11_000, 11_100), 50_250);
});
