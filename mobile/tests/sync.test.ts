import { describe, expect, it, beforeEach } from 'vitest'
import 'fake-indexeddb/auto'
import { Device, FakeServer, at } from './fakes'
import { completeTask, nextDue, remove, save, live, clock } from '../src/data'
import { parseSetup } from '../src/api'
import { idbStore } from '../src/db'
import type { Task } from '../../shared/types'

const T = (title: string, extra: Partial<Task> = {}): Task => ({ title, priority: 'M', done: false, ...extra })
let srv: FakeServer, A: Device, B: Device
beforeEach(() => { srv = new FakeServer(); A = new Device(srv); B = new Device(srv); at(0) })
const title = async (d: Device, id: string) => ((await d.store.get(id))?.data as Task | undefined)?.title

describe('sync', () => {
  it('both devices offline, then both sync: union on both', async () => {
    A.online = B.online = false
    at(1); const a = await save<Task>(A.store, 'task', undefined, T('from A'))
    at(2); const b = await save<Task>(B.store, 'task', undefined, T('from B'))
    await expect(A.sync()).rejects.toThrow()
    A.online = B.online = true
    await A.sync(); await B.sync(); await A.sync()
    for (const d of [A, B]) { expect(await title(d, a)).toBe('from A'); expect(await title(d, b)).toBe('from B') }
    expect((await A.store.all()).every((r) => !r.dirty)).toBe(true)
  })
  it('conflict: newest edit wins everywhere, regardless of sync order', async () => {
    at(1); const id = await save<Task>(A.store, 'task', undefined, T('base')); await A.sync(); await B.sync()
    at(10); await save<Task>(A.store, 'task', id, { title: 'A edit' })
    at(20); await save<Task>(B.store, 'task', id, { title: 'B edit' })
    await B.sync(); await A.sync(); await B.sync()
    expect(await title(A, id)).toBe('B edit'); expect(await title(B, id)).toBe('B edit')
    expect(srv.rows.get(id)!.data.title).toBe('B edit')
  })
  it('late push of an older edit is dropped by the server and the device converges', async () => {
    at(1); const id = await save<Task>(A.store, 'task', undefined, T('base')); await A.sync(); await B.sync()
    B.online = false; at(5); await save<Task>(B.store, 'task', id, { title: 'old offline edit' })
    at(50); await save<Task>(A.store, 'task', id, { title: 'newer' }); await A.sync()
    B.online = true; await B.sync()
    expect(srv.rows.get(id)!.data.title).toBe('newer'); expect(await title(B, id)).toBe('newer')
    expect((await B.store.get(id))!.dirty).toBe(false)
  })
  it('delete vs edit: later one wins (delete later)', async () => {
    at(1); const id = await save<Task>(A.store, 'task', undefined, T('x')); await A.sync(); await B.sync()
    at(10); await save<Task>(B.store, 'task', id, { title: 'edited' })
    at(20); await remove(A.store, id)
    await B.sync(); await A.sync(); await B.sync()
    expect(live(await B.store.all(), 'task')).toHaveLength(0); expect(live(await A.store.all(), 'task')).toHaveLength(0)
  })
  it('delete vs edit: later one wins (edit later brings it back)', async () => {
    at(1); const id = await save<Task>(A.store, 'task', undefined, T('x')); await A.sync(); await B.sync()
    at(10); await remove(A.store, id)
    at(20); await save<Task>(B.store, 'task', id, { title: 'revived' })
    await A.sync(); await B.sync(); await A.sync()
    expect(live(await A.store.all(), 'task')).toHaveLength(1); expect(await title(A, id)).toBe('revived')
  })
  it('edit during push stays dirty and is pushed next time', async () => {
    at(1); const id = await save<Task>(A.store, 'task', undefined, T('v1'))
    A.onPush = async () => { at(2); await save<Task>(A.store, 'task', id, { title: 'v2' }) }
    await A.sync()
    expect((await A.store.get(id))!.dirty).toBe(true); expect(await title(A, id)).toBe('v2')
    A.onPush = undefined; await A.sync()
    expect(srv.rows.get(id)!.data.title).toBe('v2'); expect((await A.store.get(id))!.dirty).toBe(false)
  })
  it('pulls in pages and keeps the cursor', async () => {
    for (let i = 0; i < 1203; i++) srv.push([{ id: crypto.randomUUID(), kind: 'note', data: { title: 'n' + i }, updated_at: new Date(Date.UTC(2030, 0, 1) + i).toISOString(), deleted_at: null }])
    const r = await B.sync()
    expect(r.pulled).toBeGreaterThanOrEqual(1203); expect((await B.store.all()).length).toBe(1203)
    expect(await B.store.meta('cursor')).toBeTruthy()
  })
  it('overlap re-reads recent rows without clobbering newer local edits', async () => {
    at(1); const id = await save<Task>(A.store, 'task', undefined, T('v1')); await A.sync()
    at(9); await save<Task>(A.store, 'task', id, { title: 'v2 local' })
    await A.sync()
    expect(await title(A, id)).toBe('v2 local'); expect(srv.rows.get(id)!.data.title).toBe('v2 local')
  })
  it('editing keeps unknown fields', async () => {
    const g = { account: 'a', id: 'g1' }
    at(1); const id = await save<Task>(A.store, 'task', undefined, { ...T('t'), gtask: g })
    at(2); await save<Task>(A.store, 'task', id, { title: 'renamed' })
    expect((await A.store.get(id))!.data).toMatchObject({ title: 'renamed', gtask: g })
  })
  it('updated_at is strictly increasing even within one millisecond', async () => {
    at(1); const id = await save<Task>(A.store, 'task', undefined, T('a')); const t1 = (await A.store.get(id))!.updated_at
    await save<Task>(A.store, 'task', id, { title: 'b' }); expect((await A.store.get(id))!.updated_at > t1).toBe(true)
  })
})

describe('recurrence', () => {
  const now = new Date(2030, 5, 15, 10, 0).getTime() // 15 Jun 2030 10:00 local
  it('daily date-only from an old date lands on the first day still ahead', () => { expect(nextDue(T('x', { due: '2030-06-10', hasTime: false, recur: 'daily' }), now)).toBe('2030-06-15') })
  it('daily date-only due today moves to tomorrow', () => { expect(nextDue(T('x', { due: '2030-06-15', hasTime: false, recur: 'daily' }), now)).toBe('2030-06-16') })
  it('weekly keeps the weekday', () => { expect(nextDue(T('x', { due: '2030-06-03', hasTime: false, recur: 'weekly' }), now)).toBe('2030-06-17') })
  it('monthly clamps to month end without drifting', () => { expect(nextDue(T('x', { due: '2030-01-31', hasTime: false, recur: 'monthly' }), now)).toBe('2030-06-30') })
  it('timed task keeps its clock time', () => {
    const due = new Date(2030, 5, 14, 9, 30).toISOString()
    expect(new Date(nextDue(T('x', { due, hasTime: true, recur: 'daily' }), now)!).getTime()).toBe(new Date(2030, 5, 16, 9, 30).getTime())
  })
  it('completing creates the next task and keeps the old one done', async () => {
    const s = new Device(srv).store; at(0)
    const id = await save<Task>(s, 'task', undefined, T('water plants', { due: '2000-01-01', hasTime: false, recur: 'weekly', gtask: { account: 'a', id: 'g' } }))
    await completeTask(s, (await s.get(id))!, true)
    const tasks = live(await s.all(), 'task').map((r) => r.data as Task)
    expect(tasks).toHaveLength(2); expect(tasks.filter((t) => t.done)).toHaveLength(1)
    const nx = tasks.find((t) => !t.done)!; expect(nx.gtask).toBeNull(); expect(nx.due! > '2000-01-01').toBe(true)
    expect(clock.now()).toBeTypeOf('number')
  })
})

describe('setup code and idb store', () => {
  const enc = (o: unknown) => btoa(JSON.stringify(o)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
  it('parses a good code and rejects http', () => {
    expect(parseSetup('#setup=' + enc({ u: 'https://abc.supabase.co/', k: 'key' }))).toEqual({ u: 'https://abc.supabase.co', k: 'key' })
    expect(() => parseSetup(enc({ u: 'http://abc.supabase.co', k: 'key' }))).toThrow(/https/)
    expect(() => parseSetup('garbage!!')).toThrow()
  })
  it('idb update is read-modify-write', async () => {
    await idbStore.update('1', () => ({ id: '1', kind: 'note', data: { n: 1 }, updated_at: 'x', deleted_at: null, dirty: true }))
    await idbStore.update('1', (c) => (c ? { ...c, dirty: false } : null))
    expect((await idbStore.get('1'))!.dirty).toBe(false)
    await idbStore.setMeta('cursor', 'c'); expect(await idbStore.meta('cursor')).toBe('c')
  })
})
