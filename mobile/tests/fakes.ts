import type { Item } from '../../shared/types'
import type { Pulled, Remote, Row, Store } from '../src/sync'
import { sync, ts } from '../src/sync'
import { clock } from '../src/data'

export class MemStore implements Store {
  rows = new Map<string, Row>(); m = new Map<string, string>()
  async all() { return [...this.rows.values()].map((r) => structuredClone(r)) }
  async get(id: string) { const r = this.rows.get(id); return r && structuredClone(r) }
  async update(id: string, fn: (c: Row | undefined) => Row | null) { const n = fn(this.rows.get(id)); if (n) this.rows.set(id, structuredClone(n)) }
  async meta(k: string) { return this.m.get(k) }
  async setMeta(k: string, v: string) { this.m.set(k, v) }
}
/** Same semantics as supabase/schema.sql: older updates are dropped, server_at is stamped on every accepted write. */
export class FakeServer {
  rows = new Map<string, Item & { server_at: string }>(); tick = 0; base = Date.UTC(2030, 0, 1)
  next() { return new Date(this.base + ++this.tick * 5).toISOString() }
  push(rows: Item[]) {
    for (const r of rows) {
      const old = this.rows.get(r.id)
      if (old && ts(r.updated_at) < ts(old.updated_at)) continue
      this.rows.set(r.id, { ...structuredClone(r), server_at: this.next() })
    }
  }
  pull(after: string | null, limit: number): Pulled[] {
    return [...this.rows.values()].filter((r) => !after || ts(r.server_at) > ts(after)).sort((a, b) => ts(a.server_at) - ts(b.server_at)).slice(0, limit).map((r) => structuredClone(r))
  }
}
export class Device {
  store = new MemStore(); online = true; onPush?: () => Promise<void>
  constructor(public srv: FakeServer) {}
  remote: Remote = {
    push: async (rows) => { if (!this.online) throw new Error('offline'); await this.onPush?.(); this.srv.push(rows) },
    pull: async (a, l) => { if (!this.online) throw new Error('offline'); return this.srv.pull(a, l) },
  }
  sync = () => sync(this.store, this.remote)
}
export const at = (n: number) => { clock.now = () => Date.UTC(2030, 0, 1) + n * 1000 }
