import type { Envelope } from './envelope';
import { invokeCommand } from './invoke';

type ProgressCallback = (progress: unknown) => void;

interface EventMessage {
  payload?: unknown;
}

interface EventApi {
  listen: (event: string, handler: (message: EventMessage) => void) => Promise<() => void>;
}

interface ProgressPayload {
  progressId?: string;
  progress?: unknown;
}

function eventApi(): EventApi | null {
  const holder = globalThis as { __TAURI__?: { event?: EventApi } };
  const api = holder.__TAURI__ && holder.__TAURI__.event;
  return api && typeof api.listen === 'function' ? api : null;
}

let seq = 0;

function splitCallback(args: unknown[]): { callback: ProgressCallback | null; rest: unknown[] } {
  for (let index = args.length - 1; index >= 0; index -= 1) {
    if (typeof args[index] === 'function') {
      const callback = args[index] as ProgressCallback;
      return {
        callback,
        rest: args.slice(0, index).concat(args.slice(index + 1)),
      };
    }
  }
  return { callback: null, rest: args.slice() };
}

async function run(
  events: EventApi,
  domain: string,
  method: string,
  command: string,
  args: unknown[],
  progressId: string,
  callback: ProgressCallback
): Promise<Envelope> {
  let unlisten: (() => void) | null = null;
  try {
    try {
      unlisten = await events.listen('oss:progress', (message) => {
        const payload = (message && message.payload) as ProgressPayload | undefined;
        if (!payload || payload.progressId !== progressId) return;
        callback(payload.progress);
      });
    } catch (err) {
      unlisten = null;
    }
    return await invokeCommand(domain, method, command, args);
  } finally {
    if (unlisten) unlisten();
    unlisten = null;
  }
}

export function invokeWithProgress(
  domain: string,
  method: string,
  command: string,
  args: unknown[]
): Promise<Envelope> {
  const { callback, rest } = splitCallback(args);
  const events = eventApi();
  if (!callback || !events) {
    return invokeCommand(domain, method, command, args);
  }
  seq += 1;
  const progressId = 'ossop-' + Date.now() + '-' + seq;
  const payloadArgs = rest.concat([{ progressId }]);
  return run(events, domain, method, command, payloadArgs, progressId, callback);
}