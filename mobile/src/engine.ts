import { useSyncExternalStore } from 'react'
import type { SyncStatus } from '../../shared/types'
import { ApiError, OfflineError, getCfg, getSession, makeRemote } from './api'
import { idbStore, onLocalChange } from './db'
import { sync } from './sync'

let st: SyncStatus = { state: 'off', pending: 0 }
const subs = new Set<() => void>()
const set = (p: Partial<SyncStatus>) => { st = { ...st, ...p }; subs.forEach((f) => f()) }
export const useStatus = () => useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f) } }, () => st)
let running = false, again = false, timer: number | undefined

async function countPending() { set({ pending: (await idbStore.all()).filter((r) => r.dirty).length }) }
export async function runSync(): Promise<void> {
  const cfg = getCfg()
  if (!cfg) return set({ state: 'off', email: null, error: null })
  const ses = getSession()
  if (!ses) return set({ state: 'signedout', email: null, error: null })
  if (running) { again = true; return }
  running = true
  set({ state: 'syncing', email: ses.email, error: null })
  try {
    await sync(idbStore, makeRemote(cfg))
    set({ state: 'synced', lastSync: new Date().toISOString(), error: null })
  } catch (e) {
    if (e instanceof OfflineError || !navigator.onLine) set({ state: 'offline', error: null })
    else if (e instanceof ApiError && !getSession()) set({ state: 'signedout', error: 'Your session ended. Please sign in again.' })
    else set({ state: 'failed', error: e instanceof Error ? e.message : String(e) })
  } finally {
    running = false
    await countPending()
    if (again) { again = false; void runSync() }
  }
}
let deb: number | undefined
export const kick = (ms = 400) => { clearTimeout(deb); deb = window.setTimeout(() => void runSync(), ms) }

export function startEngine() {
  const go = () => void runSync()
  const vis = () => { if (document.visibilityState === 'visible') go() }
  addEventListener('online', go); addEventListener('focus', go); document.addEventListener('visibilitychange', vis)
  const off = onLocalChange(() => { void countPending(); kick() })
  timer = window.setInterval(() => { if (document.visibilityState === 'visible') go() }, 30_000)
  go(); void countPending()
  return () => { removeEventListener('online', go); removeEventListener('focus', go); document.removeEventListener('visibilitychange', vis); off(); clearInterval(timer) }
}
export const resetStatus = () => { st = { state: 'off', pending: 0 }; subs.forEach((f) => f()) }
