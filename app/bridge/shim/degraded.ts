import { Envelope, unavailable } from './envelope';

export const MINIMAL_FALLBACK: Record<string, string[]> = {
  bootstrap: ['get'],
  system: ['getStaticServerPort', 'openExternal', 'showOpenDialog'],
};

export type DegradedApi = Record<string, Record<string, () => Promise<Envelope>>>;

export function degradedApi(): DegradedApi {
  const api: DegradedApi = {};
  for (const domain of Object.keys(MINIMAL_FALLBACK)) {
    api[domain] = {};
    for (const method of MINIMAL_FALLBACK[domain]) {
      api[domain][method] = () => Promise.resolve(unavailable(domain, method));
    }
  }
  return api;
}