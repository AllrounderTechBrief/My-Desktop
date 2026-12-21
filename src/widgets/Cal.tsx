import {Plus,CalendarDays,AlertTriangle} from 'lucide-react'
import {Card,Empty} from '../components/ui'
import {useApp} from '../lib/store'
import {useCalEvents,useCalMeta,useFilters,applyFilters,evOn,evKey,byStart,PROV,fmtYmd} from '../lib/calx'
import {EvRow,Dot} from '../components/CalParts'
import {useNow} from '../components/Shell'
import {ymdOf,addYmd,hm} from '../lib/tz'
import {ago,cn} from '../lib/util'
export function CalWidget(){
  const {go,goSettings,accounts,tasks}=useApp();const m=useCalMeta(),tz=m.tz,now=useNow(),today=ymdOf(now,tz),tom=addYmd(today,1),[f]=useFilters()
  const {events:raw,reload:_}=useCalEvents(today,tom,tz);void _;const events=applyFilters(raw,f),nowMs=+now
  const rows=[today,tom].map(d=>({d,ev:events.filter(e=>evOn(e,d,tz)).sort((a,b)=>+b.allDay-+a.allDay||byStart(a,b)),ts:f.tasks?tasks.filter(t=>!t.data.done&&t.data.hasTime&&t.data.due&&ymdOf(new Date(t.data.due),tz)===d).sort((a,b)=>a.data.due!.localeCompare(b.data.due!)):[]}))
  const none=rows.every(r=>!r.ev.length&&!r.ts.length),cal=accounts.filter(a=>a.calLastSync||a.calStatus!=='ok'||a.provider!=='google')
  return <Card title="Calendar & reminders" icon={<CalendarDays size={22} className="text-sky-400"/>} className="h-full" actions={<button className="ib" aria-label="New event" onClick={()=>{go('calendar');setTimeout(()=>window.dispatchEvent(new Event('new-event')),60)}}><Plus size={18}/></button>}>
    <div className="flex h-full min-h-0 flex-col"><div className="scroll min-h-0 flex-1">{none?<Empty icon={<CalendarDays size={28}/>} title="Nothing scheduled" text={accounts.length?'No events or timed reminders today or tomorrow.':'Connect a calendar to see all your events in one place.'} action={!accounts.length&&<div className="flex flex-wrap justify-center gap-1.5"><button className="btn btn-p" onClick={()=>goSettings('accounts')}>Google</button><button className="btn" onClick={()=>goSettings('accounts')}>Microsoft 365</button><button className="btn" onClick={()=>goSettings('accounts')}>Calendar link</button></div>}/>:rows.map((r,i)=>(r.ev.length>0||r.ts.length>0)&&<div key={r.d} className="mb-1.5"><div className="text-[14px] font-semibold">{i===0?'Today':'Tomorrow'} <span className="t2 font-normal">- {fmtYmd(r.d)}</span></div>
      {r.ev.map(e=><EvRow key={evKey(e)} e={e} now={nowMs} compact/>)}
      {r.ts.map(t=><div key={t.id} className="row"><span className="h-6 w-1 rounded bg-amber-500"/><span className="t2 w-[52px] flex-none text-[13px]">{hm(t.data.due!,tz)}</span><span className="min-w-0 flex-1 truncate text-[14px]">{t.data.title}</span><span className="t3 text-[11px]">task</span></div>)}</div>)}</div>
     {cal.length>0&&<div className="t3 scroll flex flex-none gap-x-3 whitespace-nowrap border-t pt-1.5 pb-0.5 text-[11px]" style={{borderColor:'var(--bd)'}} aria-label="Last sync per account">{cal.map(a=><span key={a.id} className={cn('flex flex-none items-center gap-1',(a.calStatus==='consent'||a.calStatus==='reconnect'||a.calStatus==='error')&&'text-amber-700 dark:text-amber-400')} title={`${PROV[a.provider]} - ${a.email}`}><Dot c={a.color}/>{a.label||a.email}: {a.calStatus==='consent'?'needs approval':a.calStatus==='reconnect'?'reconnect':a.calStatus==='error'?'error':a.calStatus==='offline'?`offline, ${ago(a.calLastSync)}`:a.calLastSync?ago(a.calLastSync):'not synced'}{(a.calStatus==='consent'||a.calStatus==='error')&&<AlertTriangle size={10}/>}</span>)}</div>}</div></Card>}
