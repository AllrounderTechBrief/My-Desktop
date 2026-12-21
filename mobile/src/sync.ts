// Pure sync logic (no browser APIs). Contract: push dirty -> pull server_at > cursor-10s, paged; LWW by updated_at.
import type { Item } from '../../shared/types'
export type Row = Item & { dirty: boolean }
export type Pulled = Item & { server_at: string }
export interface Remote {
  push(rows: Item[]): Promise<void>
  pull(after: string | null, limit: number): Promise<Pulled[]>
}
export interface Store {
  all(): Promise<Row[]>
  get(id: string): Promise<Row | undefined>
  /** atomic read-modify-write; fn returns the new row, or null to leave unchanged */
  update(id: string, fn: (cur: Row | undefined) => Row | null): Promise<void>
  meta(k: string): Promise<string | undefined>
  setMeta(k: string, v: string): Promise<void>
}
export const PAGE = 500
export const OVERLAP_MS = 10_000
export const ts = (s: string) => Date.parse(s)
export const toItem = (r: Item): Item => ({ id: r.id, kind: r.kind, data: r.data, updated_at: r.updated_at, deleted_at: r.deleted_at })

/** Remote wins only if strictly newer. Equal or older: keep local (a dirty local row is pushed). */
export function merge(cur: Row | undefined, remote: Item): Row | null {
  if (cur && ts(remote.updated_at) <= ts(cur.updated_at)) return null
  return { ...toItem(remote), dirty: false }
}

export async function pushDirty(store: Store, remote: Remote): Promise<number> {
  const rows = (await store.all()).filter((r) => r.dirty)
  for (let i = 0; i < rows.length; i += 100) {
    const chunk = rows.slice(i, i + 100)
    await remote.push(chunk.map(toItem))
    // clear dirty only if the row was not edited while the push was in flight
    for (const p of chunk) await store.update(p.id, (c) => (c && c.dirty && c.updated_at === p.updated_at ? { ...c, dirty: false } : null))
  }
  return rows.length
}

export async function pullAll(store: Store, remote: Remote): Promise<number> {
  const cur = await store.meta('cursor')
  let after = cur ? new Date(ts(cur) - OVERLAP_MS).toISOString() : null
  let max = cur ?? null
  let n = 0
  for (;;) {
    const page = await remote.pull(after, PAGE)
    for (const r of page) { await store.update(r.id, (c) => merge(c, r)); n++ }
    if (page.length) {
      const last = page[page.length - 1].server_at
      if (after && ts(last) <= ts(after) && page.length >= PAGE) break // cannot advance
      after = last
      if (!max || ts(last) > ts(max)) max = last
    }
    if (page.length < PAGE) break
  }
  if (max) await store.setMeta('cursor', max)
  return n
}

export async function sync(store: Store, remote: Remote) {
  const pushed = await pushDirty(store, remote)
  const pulled = await pullAll(store, remote)
  return { pushed, pulled }
}
