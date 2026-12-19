import {useEffect,useState} from 'react'
import {ChevronLeft,ChevronRight,Plus,Trash2,CalendarDays,List,ExternalLink} from 'lucide-react'
import {useApp} from '../lib/store'
import {api,type CalEvent} from '../lib/api'
import {useEvents,evOnDay,evStart,evEnd,monthRange} from '../lib/hooks'
import {Modal,Field,Empty,Confirm} from '../components/ui'
import {addDays,sod,ymd,hhmm,monName,fmtDay,dueDate,dueDay,cn,fromYmd,isOverdue} from '../lib/util'
const DOWS=['Mon','Tue','Wed','Thu','Fri','Sat','Sun']
export function Calendar(){
  const {accounts,tasks,go,setEditTask}=useApp();const [cur,setCur]=useState(sod(new Date())),[view,setView]=useState<'month'|'agenda'>('month'),[edit,setEdit]=useState<CalEvent|null>(null),[selDay,setSelDay]=useState(sod(new Date()))
  const {from,to}=view==='month'?monthRange(cur):{from:sod(new Date()),to:addDays(sod(new Date()),60)};const {events,reload}=useEvents(from,to)
  const blank=(d:Date):CalEvent=>({accountId:accounts[0]?.id??'',title:'',start:new Date(+sod(d)+9*36e5).toISOString(),end:new Date(+sod(d)+10*36e5).toISOString(),allDay:false,reminderMins:30})
  useEffect(()=>{const h=()=>accounts.length?setEdit(blank(selDay)):go('settings');window.addEventListener('new-event',h);return()=>window.removeEventListener('new-event',h)},[accounts,selDay])
  const first=new Date(cur.getFullYear(),cur.getMonth(),1),off=(first.getDay()+6)%7,days=Array.from({length:42},(_,i)=>addDays(first,i-off))
  const col=(id:string)=>accounts.find(a=>a.id===id)?.color??'#3b82f6'
  const tasksOn=(d:Date)=>tasks.filter(t=>!t.data.done&&dueDay(t.data)===ymd(d))
  const nav=(n:number)=>setCur(new Date(cur.getFullYear(),cur.getMonth()+n,1))
  const noAcct=accounts.length===0
  const dayList=(d:Date)=><>{events.filter(e=>evOnDay(e,d)).sort((a,b)=>+evStart(a)-+evStart(b)).map((e,i)=><button key={i} className="row w-full border-0 bg-transparent text-left" onClick={()=>setEdit(e)}><span className="h-8 w-1 rounded" style={{background:col(e.accountId)}}/><span className="t2 w-[84px] flex-none text-[13px]">{e.allDay?'All day':`${hhmm(evStart(e))}-${hhmm(evEnd(e))}`}</span><span className="min-w-0 flex-1 truncate">{e.title}</span>{e.location&&<span className="t3 truncate text-[12px]">{e.location}</span>}</button>)}
    {tasksOn(d).map(t=><button key={t.id} className="row w-full border-0 bg-transparent text-left" onClick={()=>setEditTask(t.id)}><span className="h-8 w-1 rounded bg-amber-500"/><span className="t2 w-[84px] flex-none text-[13px]">{t.data.hasTime?hhmm(dueDate(t.data)!):'Task'}</span><span className={cn('min-w-0 flex-1 truncate',isOverdue(t.data)&&'text-red-400')}>{t.data.title}</span><span className="t3 text-[11px]">task</span></button>)}</>
  return <div className="flex min-h-0 flex-1 flex-col gap-3 px-6 pb-4 max-[1100px]:px-4">
    <div className="flex flex-none items-center gap-2"><button className="ib" aria-label="Previous month" onClick={()=>nav(-1)}><ChevronLeft size={20}/></button><button className="ib" aria-label="Next month" onClick={()=>nav(1)}><ChevronRight size={20}/></button><h2 className="m-0 min-w-[150px] text-[18px] font-semibold">{monName(cur.getMonth())} {cur.getFullYear()}</h2><button className="btn" onClick={()=>{setCur(sod(new Date()));setSelDay(sod(new Date()))}}>Today</button><div className="flex-1"/>
     <div className="flex gap-1"><button className={cn('chip',view==='month'&&'on')} onClick={()=>setView('month')}><CalendarDays size={14}/>Month</button><button className={cn('chip',view==='agenda'&&'on')} onClick={()=>setView('agenda')}><List size={14}/>Agenda</button></div>
     <button className="btn btn-p" onClick={()=>noAcct?go('settings'):setEdit(blank(selDay))}><Plus size={16}/>{noAcct?'Connect Google':'New event'}</button></div>
    {noAcct&&<div className="glass flex-none p-3 text-[13px]">No Google account connected. You can still see your tasks here; connect Google to see and create events.</div>}
    {view==='month'?<div className="flex min-h-0 flex-1 gap-3 max-[1000px]:flex-col"><div className="glass flex min-h-0 flex-[3] flex-col p-2"><div className="t2 grid flex-none grid-cols-7 pb-1 text-center text-[12px]">{DOWS.map(d=><div key={d}>{d}</div>)}</div>
      <div className="grid min-h-0 flex-1 grid-cols-7 grid-rows-6 gap-px">{days.map(d=>{const evs=events.filter(e=>evOnDay(e,d)),ts=tasksOn(d),other=d.getMonth()!==cur.getMonth(),today=ymd(d)===ymd(new Date()),sel=ymd(d)===ymd(selDay);const items=[...evs.map(e=>({k:(e.id??'')+e.start,t:e.title,c:col(e.accountId)})),...ts.map(t=>({k:t.id,t:t.data.title,c:'#f59e0b'}))]
       return <button key={+d} aria-label={`${fmtDay(d)}, ${evs.length} events, ${ts.length} tasks`} className={cn('flex min-h-0 flex-col overflow-hidden rounded-lg border p-1 text-left transition',other&&'opacity-50')} style={{background:sel?'var(--card3)':'var(--card2)',borderColor:today?'#60a5fa':'transparent'}} onClick={()=>setSelDay(d)} onDoubleClick={()=>!noAcct&&setEdit(blank(d))}>
        <span className={cn('mb-0.5 text-[12px]',today&&'grid h-5 w-5 place-items-center rounded-full bg-blue-500 font-bold text-white')}>{d.getDate()}</span>
        {items.slice(0,3).map(x=><span key={x.k} className="mb-px truncate rounded px-1 text-[10.5px] leading-[15px]" style={{background:x.c+'38',borderLeft:`2px solid ${x.c}`}}>{x.t}</span>)}{items.length>3&&<span className="t3 text-[10px]">+{items.length-3} more</span>}</button>})}</div></div>
      <div className="glass scroll min-h-[160px] flex-1 p-3"><h3 className="m-0 mb-1 text-[15px] font-semibold">{fmtDay(selDay)}</h3>{dayList(selDay)}{!events.some(e=>evOnDay(e,selDay))&&!tasksOn(selDay).length&&<div className="t3 py-3 text-[13px]">Nothing on this day. Double-click a day to add an event.</div>}</div></div>
    :<div className="glass scroll min-h-0 flex-1 p-3">{Array.from({length:60},(_,i)=>addDays(sod(new Date()),i)).map(d=>{const has=events.some(e=>evOnDay(e,d))||tasksOn(d).length;return has?<div key={+d} className="mb-2"><div className="text-[14px] font-semibold">{i0(d)}</div>{dayList(d)}</div>:null})}{events.length===0&&!tasks.some(t=>t.data.due&&!t.data.done)&&<Empty icon={<CalendarDays size={30}/>} title="Nothing coming up" text="No events or dated tasks in the next 60 days."/>}</div>}
    {edit&&<EventModal ev={edit} onClose={()=>setEdit(null)} onDone={()=>{setEdit(null);reload()}}/>}</div>}
const i0=(d:Date)=>{const n=Math.round((+d-+sod(new Date()))/864e5);return(n===0?'Today - ':n===1?'Tomorrow - ':'')+fmtDay(d)}
function EventModal({ev,onClose,onDone}:{ev:CalEvent;onClose:()=>void;onDone:()=>void}){
  const {accounts,run}=useApp();const isNew=!ev.id
  const s=evStart(ev),en=evEnd(ev);const [t,setT]=useState(ev.title),[acc,setAcc]=useState(ev.accountId),[all,setAll]=useState(ev.allDay),[sd,setSd]=useState(ymd(s)),[st,setSt]=useState(ev.allDay?'09:00':hhmm(s)),[ed,setEd]=useState(ymd(ev.allDay?addDays(en,-1):en)),[et,setEt]=useState(ev.allDay?'10:00':hhmm(en)),[loc,setLoc]=useState(ev.location??''),[notes,setNotes]=useState(ev.notes??''),[rem,setRem]=useState(ev.reminderMins==null?'':String(ev.reminderMins)),[del,setDel]=useState(false),[err,setErr]=useState('')
  const save=async()=>{setErr('');if(!t.trim())return setErr('Please enter a title.');if(!acc)return setErr('Choose an account.')
   const start=all?sd:new Date(`${sd}T${st}:00`).toISOString(),end=all?ymd(addDays(fromYmd(ed),1)):new Date(`${ed}T${et}:00`).toISOString()
   if(!all&&+new Date(end)<+new Date(start))return setErr('End must be after start.');if(all&&ed<sd)return setErr('End date is before start date.')
   const r=await run(api.calSave({...ev,accountId:acc,title:t.trim(),start,end,allDay:all,location:loc||undefined,notes:notes||undefined,reminderMins:rem===''?null:+rem}),isNew?'Event created':'Event saved');if(r)onDone()}
  return <Modal title={isNew?'New event':'Edit event'} onClose={onClose} w={500} foot={<>{!isNew&&<button className="btn btn-d mr-auto" onClick={()=>setDel(true)}><Trash2 size={15}/>Delete</button>}<button className="btn" onClick={onClose}>Cancel</button><button className="btn btn-p" onClick={save}>Save</button></>}>
   <Field label="Title"><input className="input" value={t} onChange={e=>setT(e.target.value)} onKeyDown={e=>e.key==='Enter'&&save()}/></Field>
   <Field label="Calendar account"><select className="input" value={acc} onChange={e=>setAcc(e.target.value)} disabled={!isNew}>{accounts.map(a=><option key={a.id} value={a.id}>{a.label||a.email}</option>)}</select></Field>
   <label className="mb-3 flex items-center gap-2"><input type="checkbox" className="cb" checked={all} onChange={e=>setAll(e.target.checked)}/>All day</label>
   <div className="grid grid-cols-2 gap-3"><Field label="Starts"><input type="date" className="input" value={sd} onChange={e=>{setSd(e.target.value);if(e.target.value>ed)setEd(e.target.value)}}/></Field>{!all&&<Field label="Start time"><input type="time" className="input" value={st} onChange={e=>setSt(e.target.value)}/></Field>}
   <Field label="Ends"><input type="date" className="input" value={ed} onChange={e=>setEd(e.target.value)}/></Field>{!all&&<Field label="End time"><input type="time" className="input" value={et} onChange={e=>setEt(e.target.value)}/></Field>}</div>
   <Field label="Location"><input className="input" value={loc} onChange={e=>setLoc(e.target.value)}/></Field><Field label="Notes"><textarea className="input" rows={2} value={notes} onChange={e=>setNotes(e.target.value)}/></Field>
   <Field label="Reminder"><select className="input" value={rem} onChange={e=>setRem(e.target.value)}><option value="">None</option><option value="0">At time of event</option><option value="10">10 minutes before</option><option value="30">30 minutes before</option><option value="60">1 hour before</option><option value="1440">1 day before</option></select></Field>
   {ev.link&&<button className="btn mb-2" onClick={()=>run(api.open(ev.link!))}><ExternalLink size={15}/>Open in Google Calendar</button>}
   {err&&<p role="alert" className="m-0 text-[13px] text-red-400">{err}</p>}
   {del&&<Confirm msg={`Delete "${ev.title}" from Google Calendar?`} onNo={()=>setDel(false)} onYes={async()=>{const r=await run(api.calDelete(ev.accountId,ev.id!),'Event deleted');setDel(false);if(r!==undefined||true)onDone()}}/>}</Modal>}
