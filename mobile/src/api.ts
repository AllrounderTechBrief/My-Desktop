import type { Item } from '../../shared/types'
import type { Pulled, Remote } from './sync'
export interface Cfg { u: string; k: string }
export interface Session { access: string; refresh: string; exp: number; uid: string; email: string }
export class ApiError extends Error { constructor(m: string, public status = 0) { super(m) } }
export class OfflineError extends Error {}
const LS = { cfg: 'wd.cfg', ses: 'wd.session' }
const rd = <T,>(k: string): T | null => { try { return JSON.parse(localStorage.getItem(k) || 'null') } catch { return null } }
export const getCfg = () => rd<Cfg>(LS.cfg)
export const getSession = () => rd<Session>(LS.ses)
export const setCfg = (c: Cfg | null) => c ? localStorage.setItem(LS.cfg, JSON.stringify(c)) : localStorage.removeItem(LS.cfg)
export const setSession = (s: Session | null) => s ? localStorage.setItem(LS.ses, JSON.stringify(s)) : localStorage.removeItem(LS.ses)

export function b64urlDecode(s: string) {
  const b = atob(s.replace(/-/g, '+').replace(/_/g, '/').padEnd(Math.ceil(s.length / 4) * 4, '='))
  return new TextDecoder().decode(Uint8Array.from(b, (c) => c.charCodeAt(0)))
}
/** Accepts "#setup=CODE", "setup=CODE" or the bare code. Throws a readable error. */
export function parseSetup(input: string): Cfg {
  const code = input.trim().replace(/^#?setup=/, '')
  let o: any
  try { o = JSON.parse(b64urlDecode(code)) } catch { throw new Error('That code is not valid. Copy it again from the desktop app (Settings > Phone sync).') }
  if (!o || typeof o.u !== 'string' || typeof o.k !== 'string' || !o.k.trim()) throw new Error('That code is incomplete.')
  let url: URL
  try { url = new URL(o.u.trim()) } catch { throw new Error('The project address in the code is not a web address.') }
  if (url.protocol !== 'https:') throw new Error('The project address must start with https://')
  return { u: url.origin, k: o.k.trim() }
}

const net = async (f: () => Promise<Response>) => { try { return await f() } catch { throw new OfflineError('No connection') } }
const errMsg = (j: any, st: number) => j?.msg || j?.error_description || j?.message || j?.hint || (st ? `Server said ${st}` : 'Unknown error')
async function auth(cfg: Cfg, path: string, body: unknown) {
  const r = await net(() => fetch(`${cfg.u}/auth/v1/${path}`, { method: 'POST', headers: { apikey: cfg.k, 'Content-Type': 'application/json' }, body: JSON.stringify(body) }))
  const j: any = await r.json().catch(() => ({}))
  if (!r.ok) throw new ApiError(errMsg(j, r.status), r.status)
  return j
}
const toSession = (j: any, email: string): Session => ({ access: j.access_token, refresh: j.refresh_token, exp: Date.now() + (j.expires_in ?? 3600) * 1000, uid: j.user?.id ?? '', email: j.user?.email ?? email })
export async function signIn(cfg: Cfg, email: string, password: string) { const s = toSession(await auth(cfg, 'token?grant_type=password', { email, password }), email); setSession(s); return s }
/** Returns a session, or null when the project wants the email confirmed first. */
export async function signUp(cfg: Cfg, email: string, password: string) {
  const j = await auth(cfg, 'signup', { email, password })
  if (!j.access_token) return null
  const s = toSession(j, email); setSession(s); return s
}
let refreshing: Promise<Session> | null = null
export const refreshSession = (cfg: Cfg): Promise<Session> => refreshing ??= (async () => {
  const cur = getSession(); if (!cur) throw new ApiError('Signed out', 401)
  try { const s = toSession(await auth(cfg, 'token?grant_type=refresh_token', { refresh_token: cur.refresh }), cur.email); setSession(s); return s }
  catch (e) { if (e instanceof ApiError && e.status >= 400 && e.status < 500) setSession(null); throw e }
})().finally(() => { refreshing = null })
async function token(cfg: Cfg) {
  const s = getSession(); if (!s) throw new ApiError('Signed out', 401)
  return s.exp - 60_000 < Date.now() ? (await refreshSession(cfg)).access : s.access
}

export function makeRemote(cfg: Cfg): Remote {
  const call = async (path: string, init: RequestInit & { headers?: Record<string, string> }, retried = false): Promise<Response> => {
    const r = await net(async () => fetch(`${cfg.u}/rest/v1/${path}`, { ...init, headers: { apikey: cfg.k, Authorization: `Bearer ${await token(cfg)}`, 'Content-Type': 'application/json', ...init.headers } }))
    if (r.status === 401 && !retried) { await refreshSession(cfg); return call(path, init, true) }
    if (!r.ok) { const j: any = await r.json().catch(() => ({})); throw new ApiError(r.status === 401 ? 'Signed out' : errMsg(j, r.status), r.status) }
    return r
  }
  return {
    async push(rows: Item[]) {
      await call('items?on_conflict=user_id,id', { method: 'POST', headers: { Prefer: 'resolution=merge-duplicates,return=minimal' }, body: JSON.stringify(rows) })
    },
    async pull(after, limit): Promise<Pulled[]> {
      const f = after ? `&server_at=gt.${encodeURIComponent(after)}` : ''
      const r = await call(`items?select=id,kind,data,updated_at,deleted_at,server_at&order=server_at.asc&limit=${limit}${f}`, { method: 'GET' })
      return r.json()
    },
  }
}
