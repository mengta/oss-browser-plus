export interface EventMessage {
  payload?: unknown;
}

export type UnlistenFn = () => void;

export interface EventApi {
  listen: (event: string, handler: (message: EventMessage) => void) => Promise<UnlistenFn>;
}

export interface SubscriptionRecord {
  id: string;
  domain: string;
  event: string;
  canceled: boolean;
  unlisten?: UnlistenFn;
}

export function pickId(value: unknown): unknown {
  if (value && typeof value === 'object' && (value as { ok?: boolean }).ok === true) {
    return (value as { data?: unknown }).data;
  }
  return value;
}

export function idPrefix(domain: string, event: string): string {
  if (domain === 'system') return event.indexOf('drag') >= 0 ? 'drag' : 'window';
  return 'sub';
}

function defaultEventApi(): EventApi | null {
  const holder = globalThis as { __TAURI__?: { event?: EventApi } };
  const events = holder.__TAURI__ && holder.__TAURI__.event;
  if (events && typeof events.listen === 'function') return events;
  return null;
}

export class SubscriptionRegistry {
  private seq = 0;
  private records = new Map<string, SubscriptionRecord>();

  constructor(private readonly events: EventApi | null = defaultEventApi()) {}

  subscribe(domain: string, event: string, callback: (payload: unknown) => void): string {
    this.seq += 1;
    const id = idPrefix(domain, event) + '-' + this.seq;
    const record: SubscriptionRecord = { id, domain, event, canceled: false };
    this.records.set(id, record);

    const events = this.events;
    if (!events) {
      record.canceled = true;
      return id;
    }

    events
      .listen(event, (message) => {
        if (!record.canceled) callback(message ? message.payload : undefined);
      })
      .then((unlisten) => {
        if (record.canceled) {
          unlisten();
          return;
        }
        record.unlisten = unlisten;
      })
      .catch(() => {
        record.canceled = true;
      });

    return id;
  }

  unsubscribe(id: string): boolean {
    const record = this.records.get(id);
    if (!record) return false;
    this.records.delete(id);
    record.canceled = true;
    if (record.unlisten) {
      record.unlisten();
      record.unlisten = undefined;
    }
    return true;
  }

  count(): number {
    return this.records.size;
  }

  activeIds(): string[] {
    return [...this.records.values()].filter((record) => !!record.unlisten).map((record) => record.id);
  }
}