import { Envelope, failure } from './envelope';

export const BOOTSTRAP_KEY = '__OSS_BOOTSTRAP__';

export function bootstrapSnapshot(): Envelope<Record<string, unknown>> {
  const holder = globalThis as Record<string, unknown>;
  const snapshot = holder[BOOTSTRAP_KEY];
  if (!snapshot || typeof snapshot !== 'object') {
    return failure('UNAVAILABLE', 'bootstrap snapshot is not injected');
  }
  return { ok: true, data: snapshot as Record<string, unknown> };
}