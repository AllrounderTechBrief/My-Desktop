import type { Row, Store } from './sync'
const NAME = 'workdesk'
let dbp: Promise<IDBDatabase> | null = null
const open = () => dbp ??= new Promise((res, rej) => {
  const q = indexedDB.open(NAME, 1)
  q.onupgradeneeded = () => { q.result.createObjectStore('items', { keyPath: 'id' }); q.result.createObjectStore('meta') }
  q.onsuccess = () => res(q.result)
  q.onerror = () => rej(q.error)
})
const done = (t: IDBTransaction) => new Promise<void>((res, rej) => { t.oncomplete = () => res(); t.onerror = () => rej(t.error); t.onabort = () => rej(t.error) })
const req = <T,>(r: IDBRequest<T>) => new Promise<T>((res, rej) => { r.onsuccess = () => res(r.result); r.onerror = () => rej(r.error) })
const listeners = new Set<() => void>()
export const onLocalChange = (f: () => void) => { listeners.add(f); return () => { listeners.delete(f) } }
const emit = () => listeners.forEach((f) => f())

export const idbStore: Store = {
  async all() { const d = await open(); return req(d.transaction('items').objectStore('items').getAll()) as Promise<Row[]> },
  async get(id) { const d = await open(); return req(d.transaction('items').objectStore('items').get(id)) },
  async update(id, fn) {
    const d = await open(); const t = d.transaction('items', 'readwrite'); const s = t.objectStore('items')
    const cur = (await req(s.get(id))) as Row | undefined
    const next = fn(cur)
    if (next) s.put(next)
    await done(t)
    if (next) emit()
  },
  async meta(k) { const d = await open(); return req(d.transaction('meta').objectStore('meta').get(k)) },
  async setMeta(k, v) { const d = await open(); const t = d.transaction('meta', 'readwrite'); t.objectStore('meta').put(v, k); await done(t) },
}
export async function wipeLocal() {
  const d = await open(); const t = d.transaction(['items', 'meta'], 'readwrite')
  t.objectStore('items').clear(); t.objectStore('meta').clear(); await done(t); emit()
}
