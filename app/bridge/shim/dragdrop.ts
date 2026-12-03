import { Envelope, failure } from './envelope';
import { EventApi, EventMessage, UnlistenFn, idPrefix } from './subscribe';

export const DRAG_DROP_EVENT = 'tauri://drag-drop';

export type DragDropCallback = (paths: string[]) => void;

function defaultEvents(): EventApi | null {
  const holder = globalThis as { __TAURI__?: { event?: EventApi } };
  const events = holder.__TAURI__ && holder.__TAURI__.event;
  return events && typeof events.listen === 'function' ? events : null;
}

export function basename(path: string): string {
  const trimmed = path.replace(/[\\/]+$/, '');
  const index = Math.max(trimmed.lastIndexOf('/'), trimmed.lastIndexOf('\\'));
  return index >= 0 ? trimmed.slice(index + 1) : trimmed;
}

function extractPaths(payload: unknown): string[] {
  if (Array.isArray(payload)) {
    return payload.filter((item): item is string => typeof item === 'string' && item.length > 0);
  }
  if (payload && typeof payload === 'object') {
    const paths = (payload as { paths?: unknown }).paths;
    if (Array.isArray(paths)) {
      return paths.filter((item): item is string => typeof item === 'string' && item.length > 0);
    }
  }
  return [];
}

export class DragDropBridge {
  private seq = 0;
  private listeners = new Map<string, DragDropCallback>();
  private cache = new Map<string, string[]>();
  private unlisten: UnlistenFn | null = null;
  private attaching: Promise<void> | null = null;

  constructor(private readonly events: EventApi | null = defaultEvents()) {}

  attach(): Promise<void> {
    if (!this.events) return Promise.resolve();
    if (this.attaching) return this.attaching;
    this.attaching = this.events
      .listen(DRAG_DROP_EVENT, (message: EventMessage) => this.handleMessage(message))
      .then((unlisten) => {
        this.unlisten = unlisten;
      })
      .catch(() => {
        this.attaching = null;
      });
    return this.attaching;
  }

  detach(): void {
    if (this.unlisten) {
      this.unlisten();
      this.unlisten = null;
    }
    this.attaching = null;
  }

  handleMessage(message: EventMessage): void {
    this.handlePayload(message ? message.payload : undefined);
  }

  handlePayload(payload: unknown): void {
    const paths = extractPaths(payload);
    if (paths.length === 0) return;
    this.remember(paths);
    for (const callback of this.listeners.values()) {
      callback(paths.slice());
    }
  }

  subscribe(callback: DragDropCallback): string {
    this.seq += 1;
    const id = idPrefix('system', DRAG_DROP_EVENT) + '-' + this.seq;
    this.listeners.set(id, callback);
    return id;
  }

  unsubscribe(id: string): boolean {
    return this.listeners.delete(id);
  }

  getPathForFile(file: unknown): Envelope<string> {
    const name =
      file && typeof (file as { name?: unknown }).name === 'string' ? String((file as { name: string }).name) : '';
    const paths = this.cache.get(name);
    if (!paths || paths.length === 0) {
      return failure('UNAVAILABLE', 'no dropped path for ' + (name || 'unknown file'));
    }
    return { ok: true, data: paths[0] };
  }

  cachedPaths(): string[] {
    return [...this.cache.values()].flat();
  }

  clear(): void {
    this.cache.clear();
  }

  private remember(paths: string[]): void {
    for (const path of paths) {
      const name = basename(path);
      if (!name) continue;
      const list = this.cache.get(name) ?? [];
      if (!list.includes(path)) list.push(path);
      this.cache.set(name, list);
    }
  }
}