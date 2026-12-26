import {useEffect,useMemo,useRef,useState} from 'react'
import {ChevronLeft,ChevronRight,Plus,RefreshCw,Lock,Repeat,Video,PanelLeft,AlertTriangle,CalendarDays,CheckSquare} from 'lucide-react'
import {useApp} from '../lib/store'
import {api,type CalEvent,type Account,type Task} from '../lib/api'
import {useCalEvents,useCalMeta,useFilters,evOn,evKey,byStart,applyFilters,dayMins,layout,joinNow,PROV,evStyle,fmtYmd} from '../lib/calx'
import {ymdOf,addYmd,weekStart,dowOf,wallMin,hm} from '../lib/tz'
import {EvRow,EventDetail,EventEditor,Dot,type Init} from '../components/CalParts'
import {useNow} from '../components/Shell'
import {Empty} from '../components/ui'
import {ago,cn,fromYmd,fmtDayLong,monName,hhmm,pad} from '../lib/util'
type View='day'|'week'|'month'|'agenda'
const VIEWS:[View,string][]=[['day','Day'],['week','Week'],['month','Month'],['agenda','Agenda']]
const DOW=['Mon','Tue','Wed','Thu','Fri','Sat','Sun'],HH=48
const range=(a:string,n:number)=>Array.from({length:n},(_,i)=>addYmd(a,i))
const addMonths=(s:string,n:number)=>{const d=new Date(Date.UTC(+s.slice(0,4),+s.slice(5,7)-1+n,1));return`${d.getUTCFullYear()}-${pad(d.getUTCMonth()+1)}-01`}
const minStr=(m:number)=>m>=1440?'23:59':`${pad(Math.floor(m/60))}:${pad(m%60)}`
const taskDay=(t:Task,tz:string)=>t.hasTime?ymdOf(new Date(t.due!),tz):t.due!.slice(0,10)
export function Calendar(){
  const {accounts,tasks,settings,set,goSettings,setEditTask}=useApp();const m=useCalMeta(),tz=m.tz,now=useNow(),today=ymdOf(now,tz),[f,setF]=useFilters()
  const view=(VIEWS.some(v=>v[0]===settings.calView)?settings.calView:'week') as View
  const [cur,setCur]=useState(today),[open,setOpen]=useState<CalEvent|null>(null),[mk,setMk]=useState<Init|null>(null),[side,setSide]=useState(()=>innerWidth>=1200)
  const days=useMemo(()=>view==='day'?[cur]:view==='week'?range(weekStart(cur),7):view==='month'?range(weekStart(cur.slice(0,7)+'-01'),42):range(cur,30),[view,cur])
  const {events:raw,reload}=useCalEvents(days[0],days[days.length-1],tz);const events=useMemo(()=>applyFilters(raw,f),[raw,f])
  const cats=useMemo(()=>[...new Set(raw.flatMap(e=>e.categories))].sort(),[raw])
  const tks=useMemo(()=>f.tasks?tasks.filter(t=>!t.data.done&&t.data.due&&days.includes(taskDay(t.data,tz))):[],[tasks,f.tasks,days,tz])
  const nav=(n:number)=>setCur(view==='day'?addYmd(cur,n):view==='week'?addYmd(cur,7*n):view==='month'?addMonths(cur,n):addYmd(cur,30*n))
  const setView=(v:View)=>set('calView',v)
  useEffect(()=>{const h=()=>setMk({date:cur});window.addEventListener('new-event',h);return()=>window.removeEventListener('new-event',h)},[cur])
  useEffect(()=>{const h=(e:KeyboardEvent)=>{const t=e.target as HTMLElement;if(open||mk||e.ctrlKey||e.metaKey||e.altKey||/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName)||document.querySelector('[role=dialog]'))return
    if(e.key==='ArrowLeft'){nav(-1);e.preventDefault()}else if(e.key==='ArrowRight'){nav(1);e.preventDefault()}else if(e.key==='t'||e.key==='T')setCur(today)};window.addEventListener('keydown',h);return()=>window.removeEventListener('keydown',h)})
  const title=view==='day'?fmtDayLong(fromYmd(cur)):view==='week'?(()=>{const a=fromYmd(days[0]),b=fromYmd(days[6]);return a.getMonth()===b.getMonth()?`${a.getDate()} - ${b.getDate()} ${monName(b.getMonth())} ${b.getFullYear()}`:`${a.getDate()} ${monName(a.getMonth())} - ${b.getDate()} ${monName(b.getMonth())} ${b.getFullYear()}`})():view==='month'?`${monName(+cur.slice(5,7)-1)} ${cur.slice(0,4)}`:'Next 30 days'
  const jump=(d:string,v:View)=>{setCur(d);setView(v)}
  const create=(date:string,a?:number,b?:number)=>setMk({date,start:a==null?undefined:minStr(a),end:b==null?undefined:minStr(b)})
  const common={events,tasks:tks,tz,today,now:+now,onOpen:setOpen,onTask:(id:string)=>setEditTask(id)}
  return <div className="flex min-h-0 flex-1 flex-col gap-3 px-6 pb-4 max-[1100px]:px-4">
    <div className="flex flex-none flex-wrap items-center gap-2"><button className="ib" aria-label={side?'Hide calendar list':'Show calendar list'} aria-pressed={side} onClick={()=>setSide(!side)}><PanelLeft size={19}/></button>
      <button className="ib" aria-label="Previous" onClick={()=>nav(-1)}><ChevronLeft size={20}/></button><button className="ib" aria-label="Next" onClick={()=>nav(1)}><ChevronRight size={20}/></button><button className="btn" onClick={()=>setCur(today)} title="Today (T)">Today</button>
      <h2 className="m-0 min-w-[150px] text-[18px] font-semibold max-[1100px]:text-[16px]">{title}</h2><div className="flex-1"/><span className="t3 text-[12px] max-[1100px]:hidden" title="Change in Settings, Profile">{tz}</span>
      <div className="flex gap-1" role="group" aria-label="View">{VIEWS.map(([v,l])=><button key={v} className={cn('chip',view===v&&'on')} aria-pressed={view===v} onClick={()=>setView(v)}>{l}</button>)}</div>
      <button className="btn btn-p" onClick={()=>setMk({date:cur})}><Plus size={16}/>New event</button></div>
    {accounts.length===0&&<div className="glass flex flex-none flex-wrap items-center gap-3 p-3 text-[13px]"><CalendarDays size={18} className="t2"/><span className="flex-1">No calendar connected yet. Your tasks with dates still show here.</span><button className="btn btn-p" onClick={()=>goSettings('accounts')}>Connect a calendar</button></div>}
    <div className="flex min-h-0 flex-1 gap-3">{side&&<SidePanel cats={cats} reload={reload} onClose={()=>setSide(false)}/>}
      <div className="glass flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">{view==='month'?<MonthView {...common} days={days} cur={cur} onDay={d=>jump(d,'day')} onNew={d=>create(d)}/>:view==='agenda'?<Agenda {...common} days={days}/>:<TimeGrid {...common} days={days} onDay={d=>jump(d,'day')} onNew={create} week={view==='week'}/>}</div></div>
    {open&&<EventDetail ev={open} onClose={()=>setOpen(null)} onChanged={reload}/>}
    {mk&&<EventEditor init={mk} onClose={()=>setMk(null)} onDone={()=>{setMk(null);reload()}}/>}</div>}
interface VP{events:CalEvent[];tasks:{id:string;data:Task}[];tz:string;today:string;now:number;onOpen:(e:CalEvent)=>void;onTask:(id:string)=>void;days:string[]}
function TaskPill({t,tz,onClick}:{t:{id:string;data:Task};tz:string;onClick:()=>void}){return <button className="flex w-full items-center gap-1 truncate rounded px-1 text-left text-[11px] leading-[16px]" style={{background:'#f59e0b30',borderLeft:'3px solid #f59e0b'}} onClick={e=>{e.stopPropagation();onClick()}} title={`Task: ${t.data.title}`}><CheckSquare size={10} className="flex-none"/><span className="truncate">{t.data.hasTime?hm(new Date(t.data.due!),tz)+' ':''}{t.data.title}</span></button>}
function TimeGrid({events,tasks,tz,today,now,days,onOpen,onTask,onDay,onNew,week}:VP&{onDay:(d:string)=>void;onNew:(d:string,a?:number,b?:number)=>void;week:boolean}){
  const m=useCalMeta(),ref=useRef<HTMLDivElement>(null),n=days.length;const [drag,setDrag]=useState<{d:string;a:number;b:number}|null>(null)
  useEffect(()=>{if(ref.current)ref.current.scrollTop=7.5*HH},[days[0],n])// eslint-disable-line
  const cols=`52px repeat(${n},minmax(0,1fr))`,nowTop=wallMin(now,tz)/60*HH
  const slot=(e:React.PointerEvent)=>{const r=e.currentTarget.getBoundingClientRect();return Math.max(0,Math.min(1425,Math.floor((e.clientY-r.top)/HH*4)*15))}
  return <div className="flex min-h-0 flex-1 flex-col">
    <div className="grid flex-none border-b pr-[10px]" style={{gridTemplateColumns:cols,borderColor:'var(--bd)'}}><div/>{days.map(d=>{const t=d===today;return <button key={d} className="border-0 bg-transparent py-1.5 text-center" onClick={()=>onDay(d)} aria-label={`Open ${fmtYmd(d)}`}><div className="t2 text-[11.5px] uppercase">{DOW[(dowOf(d)+6)%7]}</div><div className={cn('inline-grid h-7 min-w-7 place-items-center rounded-full px-1 text-[16px] font-semibold',t&&'bg-blue-500 text-white')}>{+d.slice(8)}</div></button>})}</div>
    <div className="grid flex-none border-b pr-[10px]" style={{gridTemplateColumns:cols,borderColor:'var(--bd)'}}><div className="t3 py-1 pr-1 text-right text-[10px]">all day</div>{days.map(d=>{const ev=events.filter(e=>e.allDay&&evOn(e,d,tz)).sort(byStart),ts=tasks.filter(t=>taskDay(t.data,tz)===d);return <div key={d} className="min-h-[24px] space-y-px border-l p-px" style={{borderColor:'var(--bd)'}}>{ev.map(e=><button key={evKey(e)} title={m.tip(e)} className="flex w-full items-center gap-1 truncate rounded px-1 text-left text-[11px] leading-[16px]" style={evStyle(m.color(e),e.status)} onClick={()=>onOpen(e)}><span className="truncate">{e.title}</span>{e.recurring&&<Repeat size={9} className="flex-none"/>}{week&&n>1?null:<span className="t3 ml-auto flex-none">{m.name(e.accountId)}</span>}</button>)}{ts.map(t=><TaskPill key={t.id} t={t} tz={tz} onClick={()=>onTask(t.id)}/>)}</div>})}</div>
    <div ref={ref} className="scroll min-h-0 flex-1"><div className="relative grid" style={{gridTemplateColumns:cols,height:24*HH}}>
      <div className="relative">{Array.from({length:23},(_,i)=><span key={i} className="t3 absolute right-1.5 text-[10.5px]" style={{top:(i+1)*HH-7}}>{pad(i+1)}:00</span>)}</div>
      {days.map(d=>{const timed=events.filter(e=>!e.allDay&&evOn(e,d,tz)).sort(byStart),mins=timed.map(e=>dayMins(e,d,tz)),lay=layout(mins.map(([s,e])=>({s,e:Math.max(e,s+30)})))
        return <div key={d} className="relative border-l" style={{borderColor:'var(--bd)',backgroundColor:d===today?'color-mix(in srgb,#3b82f6 7%,transparent)':undefined,touchAction:'none'}} aria-label={`${fmtYmd(d)}, drag to create an event`}
         onPointerDown={e=>{if(e.target!==e.currentTarget||e.button!==0)return;e.currentTarget.setPointerCapture(e.pointerId);const a=slot(e);setDrag({d,a,b:a})}} onPointerMove={e=>drag?.d===d&&setDrag({...drag,b:slot(e)})}
         onPointerUp={e=>{if(drag?.d!==d)return;const lo=Math.min(drag.a,drag.b),hi=Math.max(drag.a,drag.b)+15;setDrag(null);onNew(d,lo,hi-lo<30?Math.min(lo+60,1440):hi)}} onPointerCancel={()=>setDrag(null)}>
         <div className="pointer-events-none absolute inset-0" style={{backgroundImage:'repeating-linear-gradient(to bottom,color-mix(in srgb,var(--tx) 11%,transparent) 0 1px,transparent 1px 48px)'}}/>
         {timed.map((e,i)=>{const [s,en]=mins[i],h=Math.max((en-s)/60*HH,18),L=lay[i],c=m.color(e),j=joinNow(e,now),sm=h<34
          return <button key={evKey(e)} title={m.tip(e)} onPointerDown={ev=>ev.stopPropagation()} onClick={()=>onOpen(e)} className="absolute z-[1] overflow-hidden rounded-md px-1.5 py-px text-left text-[11.5px] leading-[1.25]" style={{top:s/60*HH,height:h-1,left:`calc(${L.col/L.cols*100}% + 1px)`,width:`calc(${100/L.cols}% - 3px)`,...evStyle(c,e.status)}}>
           {L.cols>2?<div className="text-[10px] font-semibold" style={{display:'-webkit-box',WebkitLineClamp:Math.max(1,Math.floor(h/14)),WebkitBoxOrient:'vertical',overflow:'hidden'}}>{e.title}</div>:<><div className="flex items-center gap-1 font-semibold"><span className="truncate">{e.title}</span>{sm&&<span className="t3 truncate font-normal">- {m.name(e.accountId)}</span>}{e.recurring&&<Repeat size={10} className="flex-none"/>}{e.joinUrl&&<Video size={11} className={cn('flex-none',j&&'text-emerald-400')} aria-label="Has a join link"/>}{!e.editable&&<Lock size={9} className="t3 flex-none"/>}</div>
           {!sm&&<div className="t2 truncate">{hm(e.start,tz)} - {hm(e.end,tz)}</div>}{h>=58&&<div className="t3 flex items-center gap-1 truncate"><Dot c={c}/>{m.name(e.accountId)}{e.also.length>0&&` +${e.also.length}`}</div>}</>}</button>})}
         {drag?.d===d&&<div className="pointer-events-none absolute inset-x-0.5 z-[2] rounded-md bg-blue-500/30 ring-1 ring-blue-400" style={{top:Math.min(drag.a,drag.b)/60*HH,height:(Math.abs(drag.b-drag.a)+15)/60*HH}}/>}
         {d===today&&<div className="pointer-events-none absolute inset-x-0 z-[3] h-0.5 bg-red-500" style={{top:nowTop}}><i className="absolute -top-[3px] -left-1 h-2 w-2 rounded-full bg-red-500"/></div>}</div>})}</div></div></div>}
function MonthView({events,tasks,tz,today,days,cur,onOpen,onTask,onDay,onNew}:VP&{cur:string;onDay:(d:string)=>void;onNew:(d:string)=>void}){
  const m=useCalMeta(),mon=cur.slice(0,7)
  return <div className="flex min-h-0 flex-1 flex-col p-2"><div className="t2 grid flex-none grid-cols-7 pb-1 text-center text-[12px]">{DOW.map(d=><div key={d}>{d}</div>)}</div>
   <div className="grid min-h-0 flex-1 grid-cols-7 grid-rows-6 gap-px">{days.map(d=>{const ev=events.filter(e=>evOn(e,d,tz)).sort((a,b)=>+b.allDay-+a.allDay||byStart(a,b)),ts=tasks.filter(t=>taskDay(t.data,tz)===d),tot=ev.length+ts.length,max=tot>3?2:3
    return <div key={d} role="gridcell" aria-label={`${fmtYmd(d)}, ${ev.length} events`} className={cn('flex min-h-0 flex-col overflow-hidden rounded-lg border p-1',d.slice(0,7)!==mon&&'opacity-50')} style={{background:'var(--card2)',borderColor:d===today?'#60a5fa':'transparent'}} onDoubleClick={()=>onNew(d)}>
     <button className={cn('mb-0.5 grid h-5 min-w-5 flex-none place-items-center self-start rounded-full border-0 bg-transparent px-1 text-[12px]',d===today&&'!bg-blue-500 font-bold text-white')} onClick={()=>onDay(d)}>{+d.slice(8)}</button>
     {ev.slice(0,max).map(e=><button key={evKey(e)} title={m.tip(e)} className="mb-px flex w-full items-center gap-1 truncate rounded px-1 text-left text-[10.5px] leading-[15px]" style={evStyle(m.color(e),e.status)} onClick={()=>onOpen(e)}><span className="truncate">{!e.allDay&&<span className="t2">{hm(e.start,tz)} </span>}{e.title}</span><span className="t2 ml-auto flex-none rounded-sm px-0.5 text-[9px] font-semibold" aria-label={m.name(e.accountId)}>{m.name(e.accountId).split(/[^\p{L}\p{N}]+/u).filter(Boolean).map(x=>x[0]).join('').slice(0,2).toUpperCase()}</span></button>)}
     {ts.slice(0,Math.max(0,max-ev.length)).map(t=><TaskPill key={t.id} t={t} tz={tz} onClick={()=>onTask(t.id)}/>)}
     {tot>max&&<button className="t3 border-0 bg-transparent p-0 text-left text-[10.5px]" onClick={()=>onDay(d)}>+{tot-max} more</button>}</div>})}</div></div>}
function Agenda({events,tasks,tz,today,now,days,onOpen,onTask}:VP){
  const rows=days.map(d=>({d,ev:events.filter(e=>evOn(e,d,tz)).sort((a,b)=>+b.allDay-+a.allDay||byStart(a,b)),ts:tasks.filter(t=>taskDay(t.data,tz)===d)})).filter(r=>r.ev.length||r.ts.length)
  return <div className="scroll min-h-0 flex-1 p-3">{rows.length===0?<Empty icon={<CalendarDays size={30}/>} title="Nothing coming up" text="No events or dated tasks in the next 30 days with the current filters."/>:rows.map(r=><div key={r.d} className="mb-3"><div className="text-[14px] font-semibold">{r.d===today?'Today - ':r.d===addYmd(today,1)?'Tomorrow - ':''}{fmtYmd(r.d)}</div>
   {r.ev.map(e=><EvRow key={evKey(e)} e={e} now={now} onOpen={()=>onOpen(e)}/>)}
   {r.ts.map(t=><button key={t.id} className="row w-full border-0 bg-transparent text-left" onClick={()=>onTask(t.id)}><span className="h-6 w-1 rounded bg-amber-500"/><span className="t2 w-[52px] flex-none text-[13px]">{t.data.hasTime?hhmm(new Date(t.data.due!)):'Task'}</span><span className="min-w-0 flex-1 truncate">{t.data.title}</span><span className="t3 text-[11px]">task</span></button>)}</div>)}</div>}
export const acctStatus=(a:Account)=>({ok:`Synced ${a.calLastSync?ago(a.calLastSync):'- not yet'}`,syncing:'Syncing...',offline:`Offline - showing saved events${a.calLastSync?`, last synced ${ago(a.calLastSync)}`:''}`,reconnect:'Sign-in expired. Reconnect to keep syncing.',consent:'Needs administrator approval',error:a.calError||'Could not sync'}[a.calStatus]??'')
function SidePanel({cats,reload,onClose}:{cats:string[];reload:()=>void;onClose:()=>void}){
  const {accounts,cals,run,reloadCals,reloadAccounts,goSettings}=useApp(),[f,setF]=useFilters(),[busy,setBusy]=useState('')
  const refresh=async(id?:string)=>{setBusy(id??'*');await run(api.calRefresh(id));setBusy('');reloadAccounts();reloadCals();reload()}
  const toggle=async(a:string,c:string,v:boolean)=>{await run(api.calendarSet(a,c,{visible:v}));reloadCals();reload()}
  const act=(a:Account)=>a.calStatus==='reconnect'?<button className="btn btn-p !px-2 !py-0.5 text-[12px]" onClick={()=>run(api.accountReconnect(a.id),'Reconnected').then(()=>refresh(a.id))}>Reconnect</button>:a.calStatus==='consent'?<button className="btn !px-2 !py-0.5 text-[12px]" onClick={()=>goSettings('accounts')}>What to do</button>:a.calStatus==='error'||a.calStatus==='offline'?<button className="btn !px-2 !py-0.5 text-[12px]" onClick={()=>refresh(a.id)}>Try again</button>:null
  return <aside aria-label="Calendars" className="glass scroll flex w-[262px] flex-none flex-col gap-3 p-3 max-[1200px]:w-[236px]">
   <div className="flex items-center gap-1"><h3 className="m-0 flex-1 text-[14px] font-semibold">Calendars</h3><button className="ib" aria-label="Refresh all accounts" title="Refresh all" onClick={()=>refresh()}><RefreshCw size={15} className={cn(busy==='*'&&'animate-spin')}/></button><button className="ib" aria-label="Hide list" onClick={onClose}><ChevronLeft size={16}/></button></div>
   {accounts.length===0&&<div className="t2 text-[12.5px]">No accounts yet. Connect Google, Microsoft 365 or a calendar link in Settings.</div>}
   {(['google','microsoft','ics'] as const).map(p=>{const as=accounts.filter(a=>a.provider===p);return as.length>0&&<div key={p}><div className="t3 mb-1 text-[11px] font-semibold tracking-wide uppercase">{PROV[p]}</div>
    {as.map(a=>{const cs=cals.filter(c=>c.accountId===a.id),bad=a.calStatus!=='ok'&&a.calStatus!=='syncing';return <div key={a.id} className="mb-2 rounded-xl p-2" style={{background:'var(--card2)'}}>
     <div className="flex items-center gap-1.5"><Dot c={a.color}/><span className="min-w-0 flex-1 truncate text-[13px] font-semibold" title={a.email}>{a.label||a.email}</span><button className="ib !h-6 !w-6" aria-label={`Refresh ${a.label||a.email}`} onClick={()=>refresh(a.id)}><RefreshCw size={13} className={cn((busy===a.id||a.calStatus==='syncing')&&'animate-spin')}/></button></div>
     <div className={cn('mt-0.5 flex items-start gap-1 text-[11.5px]',bad&&a.calStatus!=='offline'?'text-amber-700 dark:text-amber-400':'t3')}>{bad&&<AlertTriangle size={12} className="mt-px flex-none"/>}<span>{acctStatus(a)}</span></div>{act(a)&&<div className="mt-1">{act(a)}</div>}
     <div className="mt-1.5 space-y-0.5">{cs.map(c=><label key={c.id} className="flex cursor-pointer items-center gap-1.5 text-[12.5px]"><input type="checkbox" className="cb" checked={c.visible} onChange={e=>toggle(a.id,c.id,e.target.checked)} aria-label={`Show ${c.name}`}/><Dot c={a.color}/><span className="min-w-0 flex-1 truncate" title={c.name}>{c.name}</span>{!c.editable&&<span title="Read-only: events here cannot be changed from MyDesktop Ultra" aria-label="Read-only"><Lock size={11} className="t3"/></span>}</label>)}{cs.length===0&&<div className="t3 text-[12px]">No calendars loaded yet.</div>}</div></div>})}</div>})}
   <div><div className="t3 mb-1 text-[11px] font-semibold tracking-wide uppercase">Filters</div>
    {cats.length>0&&<div className="mb-2 flex flex-wrap gap-1" role="group" aria-label="Categories">{cats.map(c=><button key={c} className={cn('chip !px-2 !py-0.5 !text-[11.5px]',f.cats.includes(c)&&'on')} aria-pressed={f.cats.includes(c)} onClick={()=>setF({cats:f.cats.includes(c)?f.cats.filter(x=>x!==c):[...f.cats,c]})}>{c}</button>)}{f.cats.length>0&&<button className="t2 border-0 bg-transparent text-[11.5px] underline" onClick={()=>setF({cats:[]})}>all</button>}</div>}
    <label className="mb-1 flex cursor-pointer items-center gap-2 text-[12.5px]"><input type="checkbox" className="cb" checked={f.link} onChange={e=>setF({link:e.target.checked})}/>Only meetings with a link</label>
    <label className="flex cursor-pointer items-center gap-2 text-[12.5px]"><input type="checkbox" className="cb" checked={f.tasks} onChange={e=>setF({tasks:e.target.checked})}/>Show tasks</label></div></aside>}
