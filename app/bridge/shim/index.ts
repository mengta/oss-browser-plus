import { CAPABILITIES, DOMAINS } from '../capabilities.generated';
import { bootstrapSnapshot } from './bootstrap';
import { degradedApi } from './degraded';
import { DragDropBridge } from './dragdrop';
import { failure, unavailable, type Envelope } from './envelope';
import { invokeCommand } from './invoke';
import { invokeWithProgress } from './progress';
import { sha256Hex } from './sha256';
import { configFromGlobals, syncCall } from './sync';

export type BridgeMethod = (...args: unknown[]) => unknown;
export interface BridgeApi {
  [domain: string]: { [method: string]: BridgeMethod };
}

export const dragDrop = new DragDropBridge();

const PROGRESS_METHODS = new Set(['deleteFiles', 'copyFiles']);
const SYNC_METHODS = new Set([
  'isAvailable',
  'protect',
  'release',
  'aesGcmEncrypt',
  'aesGcmDecrypt',
  'legacyCipher',
  'legacyDecipher',
]);

function syncCredential(spec: { domain: string; method: string }, args: unknown[]): Envelope {
  const config = configFromGlobals();
  if (!config) return unavailable(spec.domain, spec.method);
  const result = syncCall({ domain: spec.domain, method: spec.method, payload: { args }, config });
  if (result && typeof (result as Promise<Envelope>).then === 'function') {
    return failure('UNAVAILABLE', spec.domain + '.' + spec.method + ' is unavailable');
  }
  return result as Envelope;
}

export function createApi(capabilities = CAPABILITIES): BridgeApi {
  if (!Array.isArray(capabilities) || capabilities.length === 0) {
    return degradedApi() as BridgeApi;
  }

  const api: BridgeApi = {};
  for (const domain of DOMAINS) {
    api[domain] = {};
  }
  for (const spec of capabilities) {
    if (spec.expose !== true) continue;
    if (!api[spec.domain]) api[spec.domain] = {};
    if (spec.domain === 'bootstrap' && spec.method === 'get') {
      api[spec.domain][spec.method] = () => bootstrapSnapshot();
      continue;
    }
    if (spec.domain === 'system' && spec.method === 'getPathForFile') {
      api[spec.domain][spec.method] = (file: unknown) => dragDrop.getPathForFile(file);
      continue;
    }
    if (spec.domain === 'system' && spec.method === 'subscribeDragDrop') {
      api[spec.domain][spec.method] = (callback: unknown) =>
        dragDrop.subscribe(callback as (paths: string[]) => void);
      continue;
    }
    if (spec.domain === 'oss' && PROGRESS_METHODS.has(spec.method)) {
      api[spec.domain][spec.method] = (...args: unknown[]) =>
        invokeWithProgress(spec.domain, spec.method, spec.command, args);
      continue;
    }
    if (spec.domain === 'credentials' && SYNC_METHODS.has(spec.method)) {
      api[spec.domain][spec.method] = (...args: unknown[]) => syncCredential(spec, args);
      continue;
    }
    if (spec.domain === 'digest' && spec.method === 'sha256Hex') {
      api[spec.domain][spec.method] = (text: unknown) => ({
        ok: true,
        data: sha256Hex(String(text === undefined || text === null ? '' : text)),
      });
      continue;
    }
    api[spec.domain][spec.method] = (...args: unknown[]) => invokeCommand(spec.domain, spec.method, spec.command, args);
  }
  return api;
}

export function install(target: Record<string, unknown> = globalThis as Record<string, unknown>): BridgeApi {
  const api = createApi();
  target.ossBrowser = api;
  return api;
}

if (typeof window !== 'undefined') {
  install();
  void dragDrop.attach();
}