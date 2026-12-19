import {Plus,CalendarDays} from 'lucide-react'
import {Card,Empty} from '../components/ui'
import {useApp} from '../lib/store'
import {useEvents,dayRange,evOnDay,evStart} from '../lib/hooks'
import {addDays,sod,hhmm,fmtDay,dueDate,isOverdue} from '../lib/util'
export function CalWidget(){
  const {go,accounts,tasks}=useApp();const {from,to}=dayRange(2);const {events}=useEvents(from,to)
  const days=[from,addDays(from,1)]
  const rows=days.map(d=>{const evs=events.filter(e=>evOnDay(e,d)).map(e=>({k:e.id??e.title+e.start,t:e.allDay?'All day':hhmm(evStart(e)),s:+evStart(e),title:e.title,c:accounts.find(a=>a.id===e.accountId)?.color??'#3b82f6',task:false}))
    const ts=tasks.filter(t=>!t.data.done&&t.data.hasTime&&t.data.due&&+sod(dueDate(t.data)!)===+d).map(t=>({k:t.id,t:hhmm(dueDate(t.data)!),s:+dueDate(t.data)!,title:t.data.title,c:isOverdue(t.data)?'#ef4444':'#f59e0b',task:true}))
    return{d,list:[...evs,...ts].sort((a,b)=>a.s-b.s)}})
  const none=rows.every(r=>!r.list.length)
  return <Card title="Calendar & reminders" icon={<CalendarDays size={22} className="text-sky-400"/>} className="h-full" actions={<button className="ib" aria-label="New event" onClick={()=>{go('calendar');setTimeout(()=>window.dispatchEvent(new Event('new-event')),60)}}><Plus size={18}/></button>}>
    <div className="scroll h-full">{none?<Empty icon={<CalendarDays size={28}/>} title="Nothing scheduled" text={accounts.length?'No events or timed reminders today or tomorrow.':'Connect Google to see your calendar.'} action={!accounts.length&&<button className="btn btn-p" onClick={()=>go('settings')}>Connect Google</button>}/>:rows.map((r,i)=>r.list.length>0&&<div key={i} className="mb-2"><div className="mb-0.5 text-[14px] font-semibold">{i===0?'Today':'Tomorrow'} <span className="t2 font-normal">- {fmtDay(r.d)}</span></div>
      {r.list.map(e=><div key={e.k} className="flex items-center gap-2.5 py-1 text-[14px]"><span className="h-5 w-0.5 rounded" style={{background:e.c}}/><span className="t2 w-[52px] flex-none text-[13px]">{e.t}</span><span className="truncate">{e.title}</span>{e.task&&<span className="t3 ml-auto text-[11px]">task</span>}</div>)}</div>)}</div></Card>}
