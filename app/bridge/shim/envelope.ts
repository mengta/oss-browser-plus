export interface Envelope<T = unknown> {
  ok: boolean;
  data?: T;
  code?: string;
  message?: string;
  requestId?: string;
  ecCode?: string;
  hostId?: string;
  statusCode?: number;
  failures?: unknown[];
}

export function ok<T>(data: T): Envelope<T> {
  return { ok: true, data };
}

export function failure(code: string, message: string): Envelope<never> {
  return { ok: false, code, message };
}

export function unavailable(domain: string, method: string): Envelope<never> {
  return failure('UNAVAILABLE', domain + '.' + method + ' is unavailable');
}

export function isEnvelope(value: unknown): value is Envelope {
  return !!value && typeof value === 'object' && typeof (value as Envelope).ok === 'boolean';
}

export function normalize(value: unknown): Envelope {
  if (isEnvelope(value)) return value;
  return ok(value);
}

export function fromError(err: unknown): Envelope<never> {
  const source = err as { code?: string; message?: string; requestId?: string; ecCode?: string; hostId?: string; statusCode?: number };
  const out = failure(source && source.code ? source.code : 'INTERNAL', (source && source.message) || String(err));
  if (source && source.requestId) out.requestId = source.requestId;
  if (source && source.ecCode) out.ecCode = source.ecCode;
  if (source && source.hostId) out.hostId = source.hostId;
  if (source && source.statusCode) out.statusCode = source.statusCode;
  return out as Envelope<never>;
}
export function errorMessage(err: unknown): string {
  if (typeof err === 'string') return err;
  const source = err as { message?: unknown };
  if (source && typeof source.message === 'string') return source.message;
  return String(err);
}

export function isCommandMissing(err: unknown): boolean {
  return /command[\s\S]*not found/i.test(errorMessage(err));
}

export function normalizeError(err: unknown, domain: string, method: string): Envelope<never> {
  if (isCommandMissing(err)) {
    return failure(
      'UNAVAILABLE',
      domain + '.' + method + ' is not implemented in this build (' + errorMessage(err) + ')'
    );
  }
  return fromError(err);
}