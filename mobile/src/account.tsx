import { useState } from 'react'
import { ApiError, OfflineError, getCfg, getSession, parseSetup, setCfg, setSession, signIn, signUp, type Cfg } from './api'
import { wipeLocal, idbStore } from './db'
import { resetStatus, runSync, useStatus } from './engine'
import { Field, Sheet } from './ui'

const note = (e: unknown) => e instanceof OfflineError ? 'No internet connection. Try again when you are online.' : e instanceof Error ? e.message : String(e)

export function Setup({ onDone }: { onDone: (c: Cfg) => void }) {
  const [code, setCode] = useState(''); const [err, setErr] = useState('')
  const go = () => { try { const c = parseSetup(code); setCfg(c); onDone(c) } catch (e) { setErr(note(e)) } }
  return (
    <main className="center"><div className="glass card">
      <img src="./icon-192.png" alt="" width={72} height={72} /><h1>My Desktop Hub</h1>
      <p>Connect this phone to your desktop tasks and notes. In the desktop app open <b>Settings, Phone sync</b>, copy the setup code and paste it here.</p>
      <Field label="Setup code"><textarea rows={4} value={code} onChange={(e) => { setCode(e.target.value); setErr('') }} placeholder="Paste the code here" autoCapitalize="off" autoCorrect="off" spellCheck={false} /></Field>
      {err && <p className="err" role="alert">{err}</p>}
      <button className="btn primary" disabled={!code.trim()} onClick={go}>Connect</button>
      <p className="hint"><b>On iPhone:</b> first tap Share, then <b>Add to Home Screen</b>, open My Desktop Hub from your Home Screen, and paste the code there. The installed app keeps its own storage, so a code pasted in Safari will not carry over.</p>
    </div></main>
  )
}
export function Auth({ cfg, onDone, onReset }: { cfg: Cfg; onDone: () => void; onReset: () => void }) {
  const [email, setEmail] = useState(''); const [pw, setPw] = useState(''); const [busy, setBusy] = useState(false); const [msg, setMsg] = useState(''); const [err, setErr] = useState('')
  const run = async (up: boolean) => {
    setBusy(true); setErr(''); setMsg('')
    try {
      const s = up ? await signUp(cfg, email.trim(), pw) : await signIn(cfg, email.trim(), pw)
      if (s) onDone(); else setMsg('Account created. Open the confirmation email we sent, tap the link, then come back and sign in.')
    } catch (e) { setErr(e instanceof ApiError && e.status === 400 && !up ? 'Wrong email or password, or the email is not confirmed yet.' : note(e)) }
    setBusy(false)
  }
  return (
    <main className="center"><form className="glass card" onSubmit={(e) => { e.preventDefault(); void run(false) }}>
      <img src="./icon-192.png" alt="" width={72} height={72} /><h1>Sign in</h1>
      <p>Use the same email and password as on your desktop. New here? Tap Create account.</p>
      <Field label="Email"><input type="email" autoComplete="email" inputMode="email" autoCapitalize="off" value={email} onChange={(e) => setEmail(e.target.value)} /></Field>
      <Field label="Password"><input type="password" autoComplete="current-password" value={pw} onChange={(e) => setPw(e.target.value)} /></Field>
      {err && <p className="err" role="alert">{err}</p>}{msg && <p className="ok">{msg}</p>}
      <button className="btn primary" disabled={busy || !email || pw.length < 6}>{busy ? 'Please wait...' : 'Sign in'}</button>
      <button type="button" className="btn" disabled={busy || !email || pw.length < 6} onClick={() => void run(true)}>Create account</button>
      <button type="button" className="link" onClick={onReset}>Use a different setup code</button>
    </form></main>
  )
}
export function AccountSheet({ onClose, onOut }: { onClose: () => void; onOut: () => void }) {
  const s = useStatus(); const ses = getSession(); const [warn, setWarn] = useState(false)
  const out = async () => {
    const pending = (await idbStore.all()).filter((r) => r.dirty).length
    if (pending && !warn) return setWarn(true)
    setSession(null); await wipeLocal(); resetStatus(); onOut()
  }
  return (
    <Sheet title="Sync" onClose={onClose}>
      <p><b>{ses?.email ?? 'Not signed in'}</b></p>
      <p className="hint">{s.state === 'failed' ? <span className="err">{s.error}</span> : s.state === 'offline' ? 'Offline. Changes are saved on this phone and will upload when you are back online.' : s.lastSync ? `Last synced ${new Date(s.lastSync).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}.` : 'Not synced yet.'}{s.pending ? ` ${s.pending} change${s.pending > 1 ? 's' : ''} waiting to upload.` : ''}</p>
      <button className="btn primary" onClick={() => void runSync()}>Sync now</button>
      {warn && <p className="err" role="alert">{s.pending} change(s) have not reached the server yet. Signing out now will lose them. Tap again to sign out anyway.</p>}
      <button className="btn danger" onClick={() => void out()}>{warn ? 'Sign out and erase anyway' : 'Sign out'}</button>
      <p className="hint">Signing out removes your tasks and notes from this phone (they stay in your private online box).</p>
      {getCfg() && <p className="hint">Project: {getCfg()!.u.replace('https://', '')}</p>}
    </Sheet>
  )
}
