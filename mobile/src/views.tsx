import { useMemo, useState } from 'react'
import { Plus, Check, Repeat, Pin, Trash2, BellOff, CalendarDays, Cake, X, CheckSquare } from 'lucide-react'
import type { ImportantDate, Note, Task } from '../../shared/types'
import { clock, completeTask, dueMs, live, parseYmd, remove, save, ymd } from './data'
import { idbStore } from './db'
import type { Row } from './sync'
import { Empty, Field, Sheet } from './ui'

const st = idbStore
const day = (ms: number) => ymd(new Date(ms))
const fmtDay = (d: Date) => d.toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short' })
function dueLabel(t: Task) {
  const ms = dueMs(t); if (ms === null) return ''
  const d = new Date(ms), today = ymd(new Date(clock.now())), k = ymd(d)
  const tm = t.hasTime === false ? '' : ' ' + d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
  const tom = ymd(new Date(clock.now() + 864e5))
  return (k === today ? 'Today' : k === tom ? 'Tomorrow' : fmtDay(d)) + tm
}
const isOpen = (r: Row) => !(r.data as Task).done
const snoozed = (t: Task) => !!t.snoozeUntil && Date.parse(t.snoozeUntil) > clock.now()

function TaskRow({ r, open }: { r: Row; open: (r: Row) => void }) {
  const t = r.data as Task, ms = dueMs(t), late = !t.done && ms !== null && ms < clock.now()
  return (
    <div className={'row glass' + (t.done ? ' done' : '')}>
      <button className={'check p' + t.priority} aria-label={t.done ? 'Mark not done' : 'Mark done'} onClick={() => void completeTask(st, r, !t.done)}>{t.done && <Check size={16} />}</button>
      <button className="row-main" onClick={() => open(r)}>
        <span className="row-t">{t.title || 'Untitled'}</span>
        <span className="meta">
          {t.due && <span className={late ? 'late' : ''}>{dueLabel(t)}</span>}
          {t.category && <span className="tag">{t.category}</span>}
          {t.recur && <Repeat size={12} aria-label="Repeats" />}
          {snoozed(t) && <BellOff size={12} aria-label="Snoozed" />}
        </span>
      </button>
    </div>
  )
}
function QuickAdd({ due, ph }: { due?: string; ph: string }) {
  const [v, setV] = useState('')
  const add = () => { const title = v.trim(); if (!title) return; setV(''); void save<Task>(st, 'task', undefined, { title, priority: 'M', done: false, due: due ?? null, hasTime: false, category: '', recur: null, notes: '' }) }
  return <form className="quick glass" onSubmit={(e) => { e.preventDefault(); add() }}><input value={v} onChange={(e) => setV(e.target.value)} placeholder={ph} enterKeyHint="done" /><button className="icon add" aria-label="Add" disabled={!v.trim()}><Plus size={22} /></button></form>
}
const Section = ({ title, n, children }: { title: string; n?: number; children: React.ReactNode }) => <section><h3>{title}{n ? <small>{n}</small> : null}</h3><div className="list">{children}</div></section>

export function Today({ rows, openTask, goTab }: { rows: Row[]; openTask: (r: Row) => void; goTab: (t: string) => void }) {
  const now = clock.now(), today = day(now), h = new Date(now).getHours()
  const tasks = live(rows, 'task'), open = tasks.filter((r) => isOpen(r) && !snoozed(r.data as Task))
  const due = (r: Row) => dueMs(r.data as Task)
  const overdue = open.filter((r) => (due(r) ?? Infinity) < now), todays = open.filter((r) => { const d = due(r); return d !== null && d >= now && day(d) === today })
  const soon = open.filter((r) => { const d = due(r); return d !== null && day(d) > today && d < now + 7 * 864e5 }).sort((a, b) => due(a)! - due(b)!)
  const doneToday = tasks.filter((r) => { const t = r.data as Task; return t.done && t.doneAt && day(Date.parse(t.doneAt)) === today }).length
  const dates = upcoming(live(rows, 'date'), 30).slice(0, 3)
  return (
    <>
      <header className="hero"><p>{new Date(now).toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long' })}</p><h1>{h < 12 ? 'Good morning' : h < 18 ? 'Good afternoon' : 'Good evening'}</h1></header>
      <div className="stats">
        <div className="glass stat"><b className={overdue.length ? 'late' : ''}>{overdue.length}</b><span>Overdue</span></div>
        <div className="glass stat"><b>{todays.length}</b><span>Due today</span></div>
        <div className="glass stat"><b>{doneToday}</b><span>Done today</span></div>
      </div>
      <QuickAdd due={today} ph="Add a task for today" />
      {overdue.length > 0 && <Section title="Overdue" n={overdue.length}>{overdue.map((r) => <TaskRow key={r.id} r={r} open={openTask} />)}</Section>}
      <Section title="Today" n={todays.length}>{todays.length ? todays.map((r) => <TaskRow key={r.id} r={r} open={openTask} />) : <Empty text={overdue.length ? 'Nothing else due today.' : 'Nothing due today. Enjoy it!'} />}</Section>
      {soon.length > 0 && <Section title="Coming up" n={soon.length}>{soon.slice(0, 5).map((r) => <TaskRow key={r.id} r={r} open={openTask} />)}{soon.length > 5 && <button className="link" onClick={() => goTab('tasks')}>See all tasks</button>}</Section>}
      {dates.length > 0 && <Section title="Dates to remember">{dates.map((d) => <DateRow key={d.r.id} {...d} open={() => goTab('dates')} />)}</Section>}
    </>
  )
}

// ---- tasks
type TaskForm = { title: string; notes: string; date: string; time: string; priority: Task['priority']; category: string; recur: string }
export function Tasks({ rows, openTask }: { rows: Row[]; openTask: (r: Row | null) => void }) {
  const [tab, setTab] = useState<'open' | 'done'>('open')
  const all = live(rows, 'task')
  const list = useMemo(() => (tab === 'open' ? all.filter(isOpen) : all.filter((r) => !isOpen(r))).sort((a, b) => {
    const x = a.data as Task, y = b.data as Task
    if (tab === 'done') return Date.parse(y.doneAt ?? '0') - Date.parse(x.doneAt ?? '0')
    return (dueMs(x) ?? Infinity) - (dueMs(y) ?? Infinity) || 'HML'.indexOf(x.priority) - 'HML'.indexOf(y.priority)
  }), [all, tab])
  return (
    <>
      <header className="hero small"><h1>Tasks</h1></header>
      <div className="seg"><button className={tab === 'open' ? 'on' : ''} onClick={() => setTab('open')}>Open</button><button className={tab === 'done' ? 'on' : ''} onClick={() => setTab('done')}>Done</button></div>
      {tab === 'open' && <QuickAdd ph="Add a task" />}
      <div className="list">{list.length ? list.map((r) => <TaskRow key={r.id} r={r} open={openTask} />) : <Empty text={tab === 'open' ? 'No open tasks.' : 'Nothing completed yet.'} />}</div>
      <button className="fab" aria-label="New task with details" onClick={() => openTask(null)}><Plus size={26} /></button>
    </>
  )
}
export function TaskEditor({ row, cats, onClose }: { row: Row | null; cats: string[]; onClose: () => void }) {
  const t = row?.data as Task | undefined
  const d0 = t?.due ? (t.hasTime === false ? t.due : day(Date.parse(t.due))) : ''
  const tm0 = t?.due && t.hasTime !== false ? new Date(t.due).toTimeString().slice(0, 5) : ''
  const [f, setF] = useState<TaskForm>({ title: t?.title ?? '', notes: t?.notes ?? '', date: d0, time: tm0, priority: t?.priority ?? 'M', category: t?.category ?? '', recur: t?.recur ?? '' })
  const p = (x: Partial<TaskForm>) => setF({ ...f, ...x })
  const submit = async () => {
    if (!f.title.trim()) return
    const time = f.date && f.time
    const due = !f.date ? null : time ? new Date(`${f.date}T${f.time}`).toISOString() : f.date
    await save<Task>(st, 'task', row?.id, { title: f.title.trim(), notes: f.notes, due, hasTime: !!time, priority: f.priority, category: f.category.trim(), recur: (f.date && f.recur ? f.recur : null) as Task['recur'], ...(row ? {} : { done: false }) })
    onClose()
  }
  const snooze = async (ms: number) => { await save<Task>(st, 'task', row!.id, { snoozeUntil: new Date(ms).toISOString() }); onClose() }
  const tomorrow9 = () => { const d = new Date(clock.now() + 864e5); d.setHours(9, 0, 0, 0); return d.getTime() }
  return (
    <Sheet title={row ? 'Edit task' : 'New task'} onClose={onClose}>
      <Field label="Title"><input value={f.title} onChange={(e) => p({ title: e.target.value })} autoFocus={!row} /></Field>
      <div className="two"><Field label="Due date"><input type="date" value={f.date} onChange={(e) => p({ date: e.target.value })} /></Field><Field label="Time (optional)"><input type="time" value={f.time} disabled={!f.date} onChange={(e) => p({ time: e.target.value })} /></Field></div>
      <div className="seg" role="group" aria-label="Priority">{(['H', 'M', 'L'] as const).map((k) => <button key={k} className={f.priority === k ? 'on ' + k : ''} onClick={() => p({ priority: k })}>{{ H: 'High', M: 'Medium', L: 'Low' }[k]}</button>)}</div>
      <div className="two">
        <Field label="Category"><input list="cats" value={f.category} onChange={(e) => p({ category: e.target.value })} /><datalist id="cats">{cats.map((c) => <option key={c} value={c} />)}</datalist></Field>
        <Field label="Repeats"><select value={f.recur} disabled={!f.date} onChange={(e) => p({ recur: e.target.value })}><option value="">Never</option><option value="daily">Daily</option><option value="weekly">Weekly</option><option value="monthly">Monthly</option></select></Field>
      </div>
      <Field label="Notes"><textarea rows={3} value={f.notes} onChange={(e) => p({ notes: e.target.value })} /></Field>
      {row && !t!.done && <div className="chips"><span>Snooze</span><button onClick={() => void snooze(clock.now() + 36e5)}>1 hour</button><button onClick={() => void snooze(tomorrow9())}>Tomorrow</button><button onClick={() => void snooze(tomorrow9() + 6 * 864e5)}>Next week</button>{snoozed(t!) && <button onClick={() => void save<Task>(st, 'task', row.id, { snoozeUntil: null }).then(onClose)}>Clear</button>}</div>}
      <div className="actions">{row && <button className="btn danger" onClick={() => void remove(st, row.id).then(onClose)}><Trash2 size={18} /> Delete</button>}<button className="btn primary" disabled={!f.title.trim()} onClick={() => void submit()}>Save</button></div>
    </Sheet>
  )
}

// ---- notes
const COLORS = ['yellow', 'blue', 'green', 'pink', 'purple'] as const
export function Notes({ rows, openNote }: { rows: Row[]; openNote: (r: Row | null) => void }) {
  const list = live(rows, 'note').sort((a, b) => +!!(b.data as Note).pinned - +!!(a.data as Note).pinned || Date.parse(b.updated_at) - Date.parse(a.updated_at))
  return (
    <>
      <header className="hero small"><h1>Notes</h1></header>
      {list.length ? <div className="grid">{list.map((r) => {
        const n = r.data as Note, cl = n.checklist ?? []
        return <button key={r.id} className={'note glass c-' + (n.color ?? 'none')} onClick={() => openNote(r)}>
          {n.pinned && <Pin size={13} className="pin" />}<b>{n.title || 'Untitled'}</b>
          {n.body && <span className="body">{n.body}</span>}
          {cl.length > 0 && <span className="meta"><CheckSquare size={12} /> {cl.filter((c) => c.done).length}/{cl.length}</span>}
        </button>
      })}</div> : <Empty text="No notes yet. Tap + to write one." />}
      <button className="fab" aria-label="New note" onClick={() => openNote(null)}><Plus size={26} /></button>
    </>
  )
}
export function NoteEditor({ row, onClose }: { row: Row | null; onClose: () => void }) {
  const n = row?.data as Note | undefined
  const [f, setF] = useState({ title: n?.title ?? '', body: n?.body ?? '', checklist: n?.checklist ?? [], pinned: n?.pinned ?? false, color: n?.color })
  const [item, setItem] = useState('')
  const p = (x: Partial<typeof f>) => setF({ ...f, ...x })
  const addItem = () => { if (item.trim()) { p({ checklist: [...f.checklist, { text: item.trim(), done: false }] }); setItem('') } }
  const submit = async () => {
    const checklist = item.trim() ? [...f.checklist, { text: item.trim(), done: false }] : f.checklist
    if (!f.title.trim() && !f.body.trim() && !checklist.length) return onClose()
    await save<Note>(st, 'note', row?.id, { title: f.title.trim(), body: f.body, checklist, pinned: f.pinned, color: f.color }, { tags: [] } as unknown as Note)
    onClose()
  }
  return (
    <Sheet title={row ? 'Edit note' : 'New note'} onClose={onClose}>
      <Field label="Title"><input value={f.title} onChange={(e) => p({ title: e.target.value })} autoFocus={!row} /></Field>
      <Field label="Note"><textarea rows={4} value={f.body} onChange={(e) => p({ body: e.target.value })} /></Field>
      <div className="checklist">{f.checklist.map((c, i) => (
        <div className="ci" key={i}>
          {!c.head && <button className={'check' + (c.done ? ' on' : '')} aria-label="Toggle" onClick={() => p({ checklist: f.checklist.map((x, j) => j === i ? { ...x, done: !x.done } : x) })}>{c.done && <Check size={14} />}</button>}
          <input value={c.text} style={c.head ? { fontWeight: 700 } : undefined} className={c.done ? 'strike' : ''} onChange={(e) => p({ checklist: f.checklist.map((x, j) => j === i ? { ...x, text: e.target.value } : x) })} />
          <button className="icon" aria-label="Remove item" onClick={() => p({ checklist: f.checklist.filter((_, j) => j !== i) })}><X size={18} /></button>
        </div>))}
        <form className="ci" onSubmit={(e) => { e.preventDefault(); addItem() }}><Plus size={18} /><input placeholder="Add checklist item" value={item} onChange={(e) => setItem(e.target.value)} enterKeyHint="done" /></form>
      </div>
      <div className="chips"><span>Colour</span>{COLORS.map((c) => <button key={c} aria-label={c} className={'dot c-' + c + (f.color === c ? ' on' : '')} onClick={() => p({ color: f.color === c ? undefined : c })} />)}
        <button className={f.pinned ? 'on' : ''} onClick={() => p({ pinned: !f.pinned })}><Pin size={14} /> {f.pinned ? 'Pinned' : 'Pin'}</button></div>
      <div className="actions">{row && <button className="btn danger" onClick={() => void remove(st, row.id).then(onClose)}><Trash2 size={18} /> Delete</button>}<button className="btn primary" onClick={() => void submit()}>Save</button></div>
    </Sheet>
  )
}

// ---- dates
function upcoming(rows: Row[], within = 3650) {
  const today = parseYmd(day(clock.now()))
  return rows.map((r) => {
    const x = r.data as ImportantDate, base = parseYmd(x.date); let d = base
    if (x.yearly) { d = new Date(today.getFullYear(), base.getMonth(), base.getDate()); if (d < today) d = new Date(today.getFullYear() + 1, base.getMonth(), base.getDate()) }
    return { r, d, days: Math.round((d.getTime() - today.getTime()) / 864e5), years: d.getFullYear() - base.getFullYear() }
  }).filter((x) => x.days >= 0 && x.days <= within).sort((a, b) => a.days - b.days)
}
function DateRow({ r, d, days, years, open }: { r: Row; d: Date; days: number; years: number; open: () => void }) {
  const x = r.data as ImportantDate
  return <button className="row glass dt" onClick={open}><span className="ico"><Cake size={18} /></span><span className="row-main"><span className="row-t">{x.title}</span><span className="meta">{fmtDay(d)}{x.yearly && years > 0 ? ` - ${years} years` : ''}</span></span><b className={days <= 7 ? 'soon' : ''}>{days === 0 ? 'Today' : days === 1 ? 'Tomorrow' : `${days} days`}</b></button>
}
export function Dates({ rows, openDate }: { rows: Row[]; openDate: (r: Row | null) => void }) {
  const all = live(rows, 'date'), up = upcoming(all), shown = new Set(up.map((u) => u.r.id)), past = all.filter((r) => !shown.has(r.id))
  return (
    <>
      <header className="hero small"><h1>Dates</h1></header>
      {up.length || past.length ? <div className="list">{up.map((u) => <DateRow key={u.r.id} {...u} open={() => openDate(u.r)} />)}
        {past.map((r) => <button key={r.id} className="row glass dt dim" onClick={() => openDate(r)}><span className="ico"><CalendarDays size={18} /></span><span className="row-main"><span className="row-t">{(r.data as ImportantDate).title}</span><span className="meta">{(r.data as ImportantDate).date} - passed</span></span></button>)}</div> : <Empty text="No important dates yet. Tap + to add a birthday or anniversary." />}
      <button className="fab" aria-label="New date" onClick={() => openDate(null)}><Plus size={26} /></button>
    </>
  )
}
export function DateEditor({ row, onClose }: { row: Row | null; onClose: () => void }) {
  const x = row?.data as ImportantDate | undefined
  const [f, setF] = useState({ title: x?.title ?? '', date: x?.date ?? '', yearly: x?.yearly ?? true })
  return (
    <Sheet title={row ? 'Edit date' : 'New date'} onClose={onClose}>
      <Field label="What is it?"><input value={f.title} onChange={(e) => setF({ ...f, title: e.target.value })} autoFocus={!row} placeholder="Birthday, anniversary..." /></Field>
      <Field label="Date"><input type="date" value={f.date} onChange={(e) => setF({ ...f, date: e.target.value })} /></Field>
      <label className="switch"><input type="checkbox" checked={f.yearly} onChange={(e) => setF({ ...f, yearly: e.target.checked })} /> Repeats every year</label>
      <div className="actions">{row && <button className="btn danger" onClick={() => void remove(st, row.id).then(onClose)}><Trash2 size={18} /> Delete</button>}<button className="btn primary" disabled={!f.title.trim() || !f.date} onClick={() => void save<ImportantDate>(st, 'date', row?.id, { title: f.title.trim(), date: f.date, yearly: f.yearly }).then(onClose)}>Save</button></div>
    </Sheet>
  )
}
