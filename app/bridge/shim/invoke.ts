import { Envelope, normalize, normalizeError, unavailable } from './envelope';

interface TauriCore {
  invoke: (command: string, args?: unknown) => Promise<unknown> | unknown;
}

export function tauriCore(): TauriCore | null {
  const holder = globalThis as { __TAURI__?: { core?: TauriCore } };
  const tauri = holder.__TAURI__;
  if (tauri && tauri.core && typeof tauri.core.invoke === 'function') {
    return tauri.core;
  }
  return null;
}

export function invokeCommand(domain: string, method: string, command: string, args: unknown[]): Promise<Envelope> {
  const core = tauriCore();
  if (!core) return Promise.resolve(unavailable(domain, method));

  let pending: unknown;
  try {
    pending = core.invoke(command, { args });
  } catch (err) {
    return Promise.resolve(normalizeError(err, domain, method));
  }
  return Promise.resolve(pending).then(normalize, (err: unknown) => normalizeError(err, domain, method));
}