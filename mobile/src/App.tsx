import { useEffect, useState } from 'react'
import { CalendarHeart, CheckSquare, Sun, StickyNote, Cloud, CloudOff, CloudAlert, RefreshCw, Check } from 'lucide-react'
import { Auth, AccountSheet, Setup } from './account'
import { getCfg, getSession, parseSetup, setCfg, setSession, type Cfg } from './api'
import { live } from './data'
import { startEngine, useStatus } from './engine'
import { DateEditor, Dates, NoteEditor, Notes, TaskEditor, Tasks, Today } from './views'
import { useRows } from './ui'
import type { Row } from './sync'
import type { Category } from '../../shared/types'

const TABS = [['today', 'Today', Sun], ['tasks', 'Tasks', CheckSquare], ['notes', 'Notes', StickyNote], ['dates', 'Dates', CalendarHeart]] as const

function Chip({ onClick }: { onClick: () => void }) {
  const s = useStatus()
  const [Icon, label] = s.state === 'syncing' ? [RefreshCw, 'Syncing'] : s.state === 'synced' ? [s.pending ? Cloud : Check, s.pending ? `${s.pending} waiting` : 'Synced'] : s.state === 'offline' ? [CloudOff, s.pending ? `Offline, ${s.pending} waiting` : 'Offline'] : s.state === 'failed' ? [CloudAlert, 'Sync problem'] : [Cloud, 'Sign in']
  return <button className={'chip ' + s.state} onClick={onClick} aria-label={`Sync status: ${label}`}><Icon size={14} className={s.state === 'syncing' ? 'spin' : ''} />{label}</button>
}

function Main({ onOut }: { onOut: () => void }) {
  const rows = useRows(); const [tab, setTab] = useState<string>('today'); const [acct, setAcct] = useState(false)
  const [edit, setEdit] = useState<{ k: 'task' | 'note' | 'date'; r: Row | null } | null>(null)
  useEffect(startEngine, [])
  const ss = useStatus().state
  useEffect(() => { if (ss === 'signedout') onOut() }, [ss, onOut])
  const close = () => setEdit(null)
  const cats = live(rows, 'category').map((r) => (r.data as Category).name).filter(Boolean)
  const openTask = (r: Row | null) => setEdit({ k: 'task', r })
  return (
    <div className="app">
      <div className="top"><span className="brand">My Desktop Hub</span><Chip onClick={() => setAcct(true)} /></div>
      <main className="scroll" key={tab}>
        {tab === 'today' && <Today rows={rows} openTask={openTask} goTab={setTab} />}
        {tab === 'tasks' && <Tasks rows={rows} openTask={openTask} />}
        {tab === 'notes' && <Notes rows={rows} openNote={(r) => setEdit({ k: 'note', r })} />}
        {tab === 'dates' && <Dates rows={rows} openDate={(r) => setEdit({ k: 'date', r })} />}
      </main>
      <nav className="tabs glass">{TABS.map(([id, label, Icon]) => <button key={id} className={tab === id ? 'on' : ''} onClick={() => setTab(id)} aria-current={tab === id}><Icon size={22} /><span>{label}</span></button>)}</nav>
      {edit?.k === 'task' && <TaskEditor row={edit.r} cats={cats} onClose={close} />}
      {edit?.k === 'note' && <NoteEditor row={edit.r} onClose={close} />}
      {edit?.k === 'date' && <DateEditor row={edit.r} onClose={close} />}
      {acct && <AccountSheet onClose={() => setAcct(false)} onOut={onOut} />}
    </div>
  )
}

export default function App() {
  const [cfg, setC] = useState<Cfg | null>(() => {
    const m = /(?:^|[#&])setup=([^&]+)/.exec(location.hash)
    if (m) { try { const c = parseSetup(m[1]); setCfg(c) } catch { /* shown on paste screen */ } history.replaceState(null, '', location.pathname + location.search) }
    return getCfg()
  })
  const [signed, setSigned] = useState(!!getSession())
  if (!cfg) return <Setup onDone={setC} />
  if (!signed) return <Auth cfg={cfg} onDone={() => setSigned(true)} onReset={() => { setCfg(null); setSession(null); setC(null) }} />
  return <Main onOut={() => setSigned(false)} />
}
