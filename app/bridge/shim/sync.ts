import { Envelope, normalize, unavailable } from './envelope';

export interface SyncEndpointConfig {
  baseUrl: string;
  token: string;
  origin?: string;
  candidates?: string[];
}

export interface SyncResponse {
  status: number;
  body: string;
}

export interface SyncTransport {
  post: (url: string, payload: unknown, headers: Record<string, string>) => SyncResponse;
}

export type SyncMode = 'endpoint' | 'builtin' | 'async';

export interface SyncCallOptions {
  domain: string;
  method: string;
  payload?: unknown;
  config?: SyncEndpointConfig | null;
  builtin?: () => Envelope;
  transport?: SyncTransport;
}

export const DEFAULT_SYNC_ORIGIN = 'tauri://localhost';
export const SYNC_PORT_CANDIDATES = [7123, 7124, 7125, 7126];

let resolvedBaseUrl: string | null = null;

export function resetSyncResolution(): void {
  resolvedBaseUrl = null;
}

interface SyncGlobals {
  token?: string;
  ports?: number[];
}

export function configFromGlobals(): SyncEndpointConfig | null {
  const holder = globalThis as { __OSS_SYNC__?: SyncGlobals };
  const globals = holder.__OSS_SYNC__;
  if (!globals || typeof globals.token !== 'string' || globals.token.length === 0) {
    return null;
  }
  const ports =
    Array.isArray(globals.ports) && globals.ports.length > 0
      ? globals.ports
      : SYNC_PORT_CANDIDATES;
  const candidates = ports
    .filter((port) => typeof port === 'number' && port > 0)
    .map((port) => 'http://127.0.0.1:' + port);
  if (candidates.length === 0) return null;
  return { baseUrl: resolvedBaseUrl || candidates[0], token: globals.token, candidates };
}

export function resolveSyncMode(config?: SyncEndpointConfig | null, hasBuiltin = false): SyncMode {
  if (config && config.baseUrl && config.token) return 'endpoint';
  if (hasBuiltin) return 'builtin';
  return 'async';
}

export function defaultTransport(): SyncTransport {
  return {
    post(url, payload, headers) {
      const xhr = new XMLHttpRequest();
      xhr.open('POST', url, false);
      for (const key of Object.keys(headers)) {
        xhr.setRequestHeader(key, headers[key]);
      }
      xhr.send(JSON.stringify(payload === undefined ? {} : payload));
      return { status: xhr.status, body: xhr.responseText };
    },
  };
}

export function syncUrl(config: SyncEndpointConfig, domain: string, method: string): string {
  const base = config.baseUrl.replace(/\/+$/, '');
  return base + '/sync/' + domain + '/' + method;
}

function candidateUrls(config: SyncEndpointConfig): string[] {
  const bases = [resolvedBaseUrl, config.baseUrl, ...(config.candidates || [])].filter(
    (value): value is string => typeof value === 'string' && value.length > 0
  );
  const unique: string[] = [];
  for (const base of bases) {
    if (!unique.includes(base)) unique.push(base);
  }
  return unique;
}

export function syncCall(options: SyncCallOptions): Envelope | Promise<Envelope> {
  const mode = resolveSyncMode(options.config, !!options.builtin);

  if (mode === 'endpoint' && options.config) {
    const transport = options.transport || defaultTransport();
    const headers = {
      'content-type': 'application/json',
      'x-oss-token': options.config.token,
    };
    for (const baseUrl of candidateUrls(options.config)) {
      try {
        const response = transport.post(
          syncUrl({ ...options.config, baseUrl }, options.domain, options.method),
          options.payload,
          headers
        );
        if (response.status === 200) {
          resolvedBaseUrl = baseUrl;
          return normalize(JSON.parse(response.body));
        }
        if (response.status === 403) break;
      } catch {
        // 端口未监听：尝试下一个候选端口
      }
    }
    if (options.builtin) return options.builtin();
    return Promise.resolve(unavailable(options.domain, options.method));
  }

  if (mode === 'builtin' && options.builtin) return options.builtin();
  return Promise.resolve(unavailable(options.domain, options.method));
}