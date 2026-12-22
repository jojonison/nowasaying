export function computeClockOffsetMs(serverNowMs: number, clientNowMs: number): number {
    return serverNowMs - clientNowMs;
}

export function adjustedServerNowMs(clientNowMs: number, offsetMs: number): number {
    return clientNowMs + offsetMs;
}

export function shouldTriggerSync(params: {
    effectiveNowMs: number;
    targetMs: number;
    clientNowMs: number;
    retryAfterMs: number;
    inFlight: boolean;
}): boolean {
    if (params.inFlight) return false;
    if (params.clientNowMs < params.retryAfterMs) return false;
    return params.effectiveNowMs >= params.targetMs;
}

export function nextSyncRetryAfterMs(clientNowMs: number, targetMs: number, serverNowMs: number): number {
    return clientNowMs + Math.max(250, targetMs - serverNowMs + 150);
}
