import {useState} from 'react'
import {Repeat,Lock,Video,MapPin,Trash2,Pencil,ExternalLink,User as UserI} from 'lucide-react'
import {useApp} from '../lib/store'
import {api,type CalEvent} from '../lib/api'
import {useCalMeta,joinLabel,joinNow,fmtRange,plain,evFirst,evLast,PROV,evStyle} from '../lib/calx'
import {hm,fromWall,addYmd,ymdOf,zoneAbbr,offsetMin} from '../lib/tz'
import {Modal,Field,Confirm} from './ui'
import {cn} from '../lib/util'
export function JoinBtn({e,short}:{e:CalEvent;short?:boolean}){
  const {run}=useApp();if(!e.joinUrl)return null
  return <button className="btn btn-p !gap-1 !rounded-lg !px-2 !py-0.5 text-[12px]" aria-label={joinLabel(e)} onClick={ev=>{ev.stopPropagation();run(api.joinOpen(e.joinUrl!))}}><Video size={13}/>{short?'Join':joinLabel(e)}</button>}
export const Dot=({c}:{c:string})=><i className="inline-block h-2.5 w-2.5 flex-none rounded-full" style={{background:c}}/>
/** One agenda/widget row: colour bar, time, title, source label, join button (10 min before until end). */
export function EvRow({e,onOpen,now,compact}:{e:CalEvent;onOpen?:()=>void;now:number;compact?:boolean}){
  const m=useCalMeta(),c=m.color(e),j=joinNow(e,now)
  const title=<span className={cn('flex min-w-0 items-center gap-1.5 text-[14px]',e.status==='declined'&&'opacity-50 line-through')}><span className="truncate">{e.title}</span>{e.recurring&&<Repeat size={12} className="t3 flex-none" aria-label="Repeats"/>}{e.status==='tentative'&&<span className="t3 flex-none text-[11px]">tentative</span>}</span>
  const src=<span className="t3 flex min-w-0 items-center gap-1 truncate text-[11.5px]"><Dot c={c}/><span className="truncate">{m.name(e.accountId)}{!compact&&e.location?` - ${e.location}`:''}{e.also.length>0&&` - Also in: ${m.also(e).join(', ')}`}</span></span>
  return <div role={onOpen?'button':undefined} tabIndex={onOpen?0:undefined} className={cn('row w-full text-left',onOpen&&'cursor-pointer',compact&&'!py-1')} title={m.tip(e)} onClick={onOpen} onKeyDown={ev=>{if(onOpen&&(ev.key==='Enter'||ev.key===' ')){ev.preventDefault();onOpen()}}}>
    <span className={cn('w-1 flex-none self-stretch rounded',compact?'min-h-6':'min-h-9')} style={{background:c,...(e.status==='tentative'?{opacity:.6}:{})}}/>
    <span className="t2 w-[52px] flex-none text-[13px]">{e.allDay?'All day':hm(e.start,m.tz)}</span>
    {compact?<span className="min-w-0 flex-1"><span className="flex min-w-0 items-center gap-2">{title}<span className="ml-auto max-w-[42%] flex-none">{src}</span></span>{j&&<span className="mt-1 block"><JoinBtn e={e}/></span>}</span>
     :<span className="min-w-0 flex-1">{title}{src}{j&&<span className="mt-1 block"><JoinBtn e={e}/></span>}</span>}</div>}
export function EventDetail({ev,onClose,onChanged}:{ev:CalEvent;onClose:()=>void;onChanged:()=>void}){
  const m=useCalMeta(),{run}=useApp();const [ask,setAsk]=useState<'edit'|'delete'|null>(null),[edit,setEdit]=useState<'one'|'all'|null>(null),[del,setDel]=useState<'one'|'all'|null>(null)
  const c=m.color(ev),notes=plain(ev.notes),start=new Date(ev.start)
  const act=(k:'edit'|'delete')=>ev.recurring?setAsk(k):k==='edit'?setEdit('one'):setDel('one')
  if(edit)return <EventEditor ev={ev} scope={edit} onClose={onClose} onDone={()=>{onChanged();onClose()}}/>
  if(ask)return <Modal title={ask==='edit'?'Edit repeating event':'Delete repeating event'} onClose={()=>setAsk(null)} w={380} foot={<button className="btn" onClick={()=>setAsk(null)}>Cancel</button>}>
    <p className="t2 mt-0 text-[13.5px]">"{ev.title}" repeats. Which events do you want to {ask==='edit'?'change':'delete'}?</p><div className="flex gap-2"><button className="btn btn-p flex-1 justify-center" onClick={()=>{const a=ask;setAsk(null);a==='edit'?setEdit('one'):setDel('one')}}>This event</button><button className="btn flex-1 justify-center" onClick={()=>{const a=ask;setAsk(null);a==='edit'?setEdit('all'):setDel('all')}}>All events</button></div></Modal>
  if(del)return <Confirm msg={`Delete ${del==='all'?'all events of':''} "${ev.title}" from ${PROV[ev.provider]}, ${m.name(ev.accountId)}?`} onNo={()=>setDel(null)} onYes={async()=>{const r=await run(api.calDelete(ev.accountId,ev.calendarId,ev.id!,del).then(()=>true),'Event deleted');setDel(null);if(r){onChanged();onClose()}}}/>
  return <Modal title="Event" onClose={onClose} w={440} foot={<>{ev.editable?<><button className="btn btn-d mr-auto" onClick={()=>act('delete')}><Trash2 size={15}/>Delete</button><button className="btn btn-p" onClick={()=>act('edit')}><Pencil size={15}/>Edit</button></>:<span className="t2 mr-auto flex items-center gap-1.5 text-[12.5px]"><Lock size={13}/>Read-only: {ev.readOnlyReason||'this calendar cannot be changed here'}</span>}<button className="btn" onClick={onClose}>Close</button></>}>
    <div className="flex gap-3 pt-1"><span className="w-1.5 flex-none rounded" style={evStyle(c,ev.status)}/><div className="min-w-0 flex-1"><h3 className="m-0 flex items-center gap-2 text-[18px] font-semibold">{ev.title}{ev.recurring&&<Repeat size={15} className="t3" aria-label="Repeats"/>}</h3>
      <div className="t2 mt-1 text-[13.5px]">{fmtRange(ev,m.tz)}</div><div className="t3 text-[12px]">Shown in {m.tz} ({zoneAbbr(start,m.tz)}){ev.tz&&ev.tz!==m.tz?`; created in ${ev.tz}`:''}</div>
      {ev.status&&ev.status!=='confirmed'&&<div className="t2 mt-1 text-[12.5px] capitalize">{ev.status==='free'?'Shown as free':ev.status}</div>}</div></div>
    <div className="mt-3 flex items-center gap-2 rounded-lg p-2 text-[13px]" style={{background:'var(--card2)'}}><Dot c={c}/><div className="min-w-0"><b>{m.name(ev.accountId)}</b> <span className="t2">{PROV[ev.provider]}{m.calName(ev.accountId,ev.calendarId)?` - ${m.calName(ev.accountId,ev.calendarId)}`:''}</span>{ev.also.length>0&&<div className="t2 text-[12.5px]">Also in: {m.also(ev).join(', ')}</div>}</div></div>
    {ev.joinUrl&&<div className="mt-3"><JoinBtn e={ev}/></div>}
    {ev.location&&<div className="mt-3 flex gap-2 text-[13.5px]"><MapPin size={16} className="t3 mt-0.5 flex-none"/><span>{ev.location}</span></div>}
    {ev.organizer&&<div className="mt-2 flex gap-2 text-[13.5px]"><UserI size={16} className="t3 mt-0.5 flex-none"/><span><span className="t2">Organiser: </span>{ev.organizer}</span></div>}
    {ev.categories.length>0&&<div className="mt-2 flex flex-wrap gap-1">{ev.categories.map(x=><span key={x} className="chip !py-0.5 !text-[11.5px]">{x}</span>)}</div>}
    {notes&&<p className="t2 mt-3 mb-0 max-h-40 overflow-auto whitespace-pre-wrap text-[13px]">{notes}</p>}
    {ev.link&&<button className="btn mt-3" onClick={()=>run(api.open(ev.link!))}><ExternalLink size={14}/>Open in {PROV[ev.provider]}</button>}</Modal>}
const REMS:[string,string][]=[['','None'],['0','At time of event'],['10','10 minutes before'],['30','30 minutes before'],['60','1 hour before'],['1440','1 day before']]
const RECUR:[string,string][]=[['','Does not repeat'],['daily','Every day'],['weekdays','Every weekday'],['weekly','Every week'],['monthly','Every month'],['yearly','Every year']]
export interface Init{date:string;start?:string;end?:string;allDay?:boolean}
export function EventEditor({ev,init,scope='one',onClose,onDone}:{ev?:CalEvent;init?:Init;scope?:'one'|'all';onClose:()=>void;onDone:()=>void}){
  const {cals,accounts,settings,set,run}=useApp(),m=useCalMeta(),tz=m.tz,isNew=!ev,all=scope==='all'
  const eds=cals.filter(c=>c.editable&&!['consent','reconnect'].includes(m.acct(c.accountId)?.calStatus??'')),groups=accounts.map(a=>({a,cs:eds.filter(c=>c.accountId===a.id)})).filter(g=>g.cs.length)
  const cur=ev?cals.find(c=>c.accountId===ev.accountId&&c.id===ev.calendarId):undefined
  const last=eds.find(c=>`${c.accountId}|${c.id}`===settings.calLast)??eds.find(c=>c.primary)??eds[0]
  const [ck,setCk]=useState(cur?`${cur.accountId}|${cur.id}`:ev?`${ev.accountId}|${ev.calendarId}`:last?`${last.accountId}|${last.id}`:'')
  const s0=ev&&!ev.allDay?new Date(ev.start):null,e0=ev&&!ev.allDay?new Date(ev.end):null
  const [t,setT]=useState(ev?.title??''),[ad,setAd]=useState(ev?.allDay??init?.allDay??false),[sd,setSd]=useState(ev?evFirst(ev,tz):init!.date),[st,setSt]=useState(s0?hm(s0,tz):init?.start??'09:00'),[ed,setEd]=useState(ev?(ev.allDay?evLast(ev,tz):ymdOf(+e0!,tz)):init!.date),[et,setEt]=useState(e0?hm(e0,tz):init?.end??'10:00')
  const [rec,setRec]=useState<string>(ev?.recur??''),[until,setUntil]=useState(ev?.recurUntil?.slice(0,10)??''),[loc,setLoc]=useState(ev?.location??''),[rem,setRem]=useState(ev?.reminderMins==null?(isNew?'10':''):String(ev.reminderMins)),[notes,setNotes]=useState(plain(ev?.notes)),[err,setErr]=useState('')
  const lockT=all,oneOfSeries=!!ev?.recurring&&scope==='one'
  const sel=cals.find(c=>`${c.accountId}|${c.id}`===ck)
  const save=async()=>{setErr('');if(!t.trim())return setErr('Please enter a title.');if(!sel)return setErr('Choose a calendar to save to.')
    let start=ev?.start??'',end=ev?.end??''
    if(!lockT){if(ad){start=sd;end=addYmd(ed,1);if(ed<sd)return setErr('The end date is before the start date.')}else{const a=fromWall(sd,st,tz),b=fromWall(ed,et,tz);if(+b<=+a)return setErr('The end must be after the start.');start=a.toISOString();end=b.toISOString()}}
    const out:CalEvent={...(ev??{}),accountId:sel.accountId,calendarId:sel.id,provider:sel.provider,title:t.trim(),start,end,allDay:lockT?ev!.allDay:ad,tz:ev?.tz??tz,location:loc.trim()||null,notes:notes.trim()||null,reminderMins:rem===''?null:+rem,categories:ev?.categories??[],editable:true,recurring:oneOfSeries?true:!!rec,recur:oneOfSeries?ev?.recur??null:(rec||null) as CalEvent['recur'],recurUntil:oneOfSeries?ev?.recurUntil??null:rec&&until?until:null,also:ev?.also??[]}
    if(!lockT&&!ad)out.tz=tz
    const r=await run(api.calSave(out,scope).then(()=>true),`Saved to ${sel.name}, ${m.name(sel.accountId)}`);if(r){if(isNew)set('calLast',ck);onDone()}}
  if(!eds.length)return <Modal title="New event" onClose={onClose} w={420} foot={<button className="btn" onClick={onClose}>Close</button>}><p className="t2 m-0">No calendar you can add events to yet. Connect Google or Microsoft 365 in Settings, then Accounts. Calendar links are read-only.</p></Modal>
  const z=<span className="t3 text-[11.5px]">Times are in {tz} ({zoneAbbr(fromWall(sd,ad?'12:00':st,tz),tz)}, UTC{(o=>(o<0?'-':'+')+String(Math.floor(Math.abs(o)/60)).padStart(2,'0')+':'+String(Math.abs(o)%60).padStart(2,'0'))(offsetMin(fromWall(sd,ad?'12:00':st,tz),tz))})</span>
  return <Modal title={isNew?'New event':all?'Edit all events':ev?.recurring?'Edit this event':'Edit event'} onClose={onClose} w={520} foot={<><button className="btn" onClick={onClose}>Cancel</button><button className="btn btn-p" onClick={save}>Save</button></>}>
    <Field label={isNew?'Save to calendar':'Calendar (cannot be changed)'}><select className="input" value={ck} onChange={e=>setCk(e.target.value)} disabled={!isNew}>{!isNew&&!cur&&<option value={ck}>{m.name(ev!.accountId)}</option>}{groups.map(g=><optgroup key={g.a.id} label={`${g.a.label||g.a.email} - ${PROV[g.a.provider]}`}>{g.cs.map(c=><option key={c.id} value={`${c.accountId}|${c.id}`}>{c.name}</option>)}</optgroup>)}</select></Field>
    <Field label="Title"><input className="input" value={t} onChange={e=>setT(e.target.value)} onKeyDown={e=>e.key==='Enter'&&save()}/></Field>
    {lockT&&<p className="t2 mt-0 mb-3 rounded-lg p-2 text-[12.5px]" style={{background:'var(--card2)'}}>You are changing every event in this series, so the date and time cannot be changed here. To move one occurrence, edit "This event" instead.</p>}
    <label className="mb-3 flex items-center gap-2"><input type="checkbox" className="cb" checked={ad} disabled={lockT} onChange={e=>setAd(e.target.checked)}/>All day</label>
    <div className="grid grid-cols-2 gap-x-3"><Field label="Starts"><input type="date" className="input" disabled={lockT} value={sd} onChange={e=>{setSd(e.target.value);if(e.target.value>ed)setEd(e.target.value)}}/></Field>{!ad?<Field label="Start time"><input type="time" className="input" disabled={lockT} value={st} onChange={e=>setSt(e.target.value)}/></Field>:<div/>}
      <Field label={ad?'Ends (last day)':'Ends'}><input type="date" className="input" disabled={lockT} value={ed} onChange={e=>setEd(e.target.value)}/></Field>{!ad?<Field label="End time"><input type="time" className="input" disabled={lockT} value={et} onChange={e=>setEt(e.target.value)}/></Field>:<div/>}</div>
    <div className="-mt-1 mb-3">{z}</div>
    {!oneOfSeries&&<div className="grid grid-cols-2 gap-x-3"><Field label="Repeat"><select className="input" value={rec} onChange={e=>setRec(e.target.value)}>{RECUR.map(([v,l])=><option key={v} value={v}>{l}</option>)}</select></Field>{rec?<Field label="Repeat until (optional)"><input type="date" className="input" value={until} onChange={e=>setUntil(e.target.value)}/></Field>:<div/>}</div>}
    <Field label="Location"><input className="input" value={loc} onChange={e=>setLoc(e.target.value)}/></Field>
    <Field label="Reminder"><select className="input" value={rem} onChange={e=>setRem(e.target.value)}>{REMS.map(([v,l])=><option key={v} value={v}>{l}</option>)}</select></Field>
    <Field label="Notes"><textarea className="input" rows={3} value={notes} onChange={e=>setNotes(e.target.value)}/></Field>
    {err&&<p role="alert" className="m-0 text-[13px] text-red-400">{err}</p>}</Modal>}
