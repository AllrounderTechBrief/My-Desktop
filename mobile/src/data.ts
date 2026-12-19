import type { Item, Kind, Task } from '../../shared/types'
import type { Row, Store } from './sync'
export const clock = { now: () => Date.now() }
export const uuid = () => crypto.randomUUID()
export const pad = (n: number) => String(n).padStart(2, '0')
export const ymd = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
export const parseYmd = (s: string) => { const [y, m, d] = s.split('-').map(Number); return new Date(y, m - 1, d) }
export const stamp = (prev?: string) => new Date(Math.max(clock.now(), prev ? Date.parse(prev) + 1 : 0)).toISOString()

/** Create or edit. Edits merge into existing data so unknown fields (gtask, gevent...) survive. */
export async function save<T>(store: Store, kind: Kind, id: string | undefined, patch: Partial<T>, base?: T): Promise<string> {
  const rid = id ?? uuid()
  await store.update(rid, (c) => ({ id: rid, kind, data: { ...(c?.data ?? base ?? {}), ...patch }, updated_at: stamp(c?.updated_at), deleted_at: null, dirty: true }))
  return rid
}
export const remove = (store: Store, id: string) =>
  store.update(id, (c) => (c ? { ...c, deleted_at: stamp(c.updated_at), updated_at: stamp(c.updated_at), dirty: true } : null))

/** Due as an instant. Date-only tasks are due at the end of that local day. */
export function dueMs(t: Task): number | null {
  if (!t.due) return null
  if (t.hasTime === false || /^\d{4}-\d\d-\d\d$/.test(t.due)) { const d = parseYmd(t.due); d.setHours(23, 59, 59, 999); return d.getTime() }
  return Date.parse(t.due)
}
const addUnits = (base: Date, r: 'daily' | 'weekly' | 'monthly', n: number) => {
  const d = new Date(base)
  if (r === 'monthly') { const day = base.getDate(); d.setDate(1); d.setMonth(base.getMonth() + n); const last = new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate(); d.setDate(Math.min(day, last)) }
  else d.setDate(base.getDate() + n * (r === 'weekly' ? 7 : 1))
  return d
}
/** Next due strictly after `now`, stepping from the old due. Keeps the old due's format. */
export function nextDue(t: Task, now = clock.now()): string | null {
  if (!t.recur || !t.due) return null
  const dateOnly = t.hasTime === false || /^\d{4}-\d\d-\d\d$/.test(t.due)
  const base = dateOnly ? parseYmd(t.due) : new Date(t.due)
  for (let n = 1; n < 5000; n++) {
    const d = addUnits(base, t.recur, n)
    const inst = dateOnly ? new Date(d.getFullYear(), d.getMonth(), d.getDate(), 23, 59, 59, 999).getTime() : d.getTime()
    if (inst > now) return dateOnly ? ymd(d) : d.toISOString()
  }
  return null
}

export async function completeTask(store: Store, row: Row, done: boolean) {
  const t = row.data as Task
  await save<Task>(store, 'task', row.id, { done, doneAt: done ? new Date(clock.now()).toISOString() : null })
  if (done && !t.done && t.recur && t.due) {
    const due = nextDue(t)
    if (due) await save<Task>(store, 'task', undefined, { ...t, due, done: false, doneAt: null, snoozeUntil: null, gtask: null, gevent: null })
  }
}
export const live = (rows: Row[], kind: Kind): Row[] => rows.filter((r) => r.kind === kind && !r.deleted_at)
export type { Item }
