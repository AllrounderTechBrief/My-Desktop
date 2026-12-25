import {useMemo,useState} from 'react'
import {Sun,Video,NotebookPen,MoonStar} from 'lucide-react'
import {Card,Confirm} from '../components/ui'
import {useApp} from '../lib/store'
import {api,type CalEvent,type Note,type Task} from '../lib/api'
import {useEvents} from '../lib/hooks'
import {addDays,dueDate,sod,ymd} from '../lib/util'
import {joinLabel,joinNow} from '../lib/calx'

const hm=(s:string)=>new Date(s).toLocaleTimeString([],{hour:'2-digit',minute:'2-digit'})
const first=(l:CalEvent[])=>[...l].sort((a,b)=>+new Date(a.start)-+new Date(b.start))[0]
/** Meeting prep and end-of-day review. Never closes apps; moving tasks asks first. */
export function DayWidget(){
  const {tasks,notes,run,reload,go,setOpenNote,toast}=useApp();const [ask,setAsk]=useState(false)
  const t0=useMemo(()=>sod(new Date()),[]),t1=addDays(t0,1),{events}=useEvents(t0,addDays(t0,2)),now=Date.now()
  const next=first(events.filter(e=>!e.allDay&&+new Date(e.end)>now&&+new Date(e.start)<+t1)),tom=first(events.filter(e=>!e.allDay&&+new Date(e.start)>=+t1))
  const doneToday=tasks.filter(t=>t.data.done&&t.data.doneAt&&+new Date(t.data.doneAt)>=+t0).length
  const left=tasks.filter(t=>{if(t.data.done)return false;const d=dueDate(t.data);return !!d&&d<t1}),movable=left.filter(t=>!t.data.recur)
  const meetingNote=async()=>{if(!next)return;const title=`Meeting: ${next.title} (${ymd(new Date(next.start))})`,f=notes.find(n=>n.data.title===title)
    if(f){setOpenNote(f.id);go('notes');return}
    const r=await run(api.save('note',{title,body:'',checklist:['Agenda','Decisions','Actions'].map(text=>({text,done:false,head:true})),tags:['meeting'],pinned:false,color:'blue'} as Note))
    if(r){await reload('note');setOpenNote(r.id);go('notes')}}
  const moveAll=async()=>{setAsk(false);let n=0
    for(const t of movable){const d=t.data,due=d.hasTime&&d.due?(()=>{const x=new Date(d.due!),y=addDays(t1,0);y.setHours(x.getHours(),x.getMinutes(),0,0);return y.toISOString()})():ymd(t1)
      if(await run(api.save('task',{...d,due} as Task,t.id))!==undefined)n++}
    await reload('task');toast(`${n} task${n===1?'':'s'} moved to tomorrow`,'ok')}
  return <Card title="My day" icon={<Sun size={18}/>} className="h-full">
    <div className="scroll h-full min-h-0 space-y-3 overflow-auto text-[13.5px]">
      <div><div className="t3 mb-1 text-[12px] font-medium uppercase tracking-wide">Next meeting</div>
        {next?<><div className="flex items-center gap-2"><Video size={15} className="t3 shrink-0"/><span className="min-w-0 flex-1 truncate">{next.title} · {hm(next.start)}{next.location?` · ${next.location}`:''}</span></div>
          <div className="mt-1.5 flex gap-2">{joinNow(next,now)&&<button className="btn btn-p !py-1 text-[12.5px]" onClick={()=>api.joinOpen(next.joinUrl!).catch(()=>{})}>{joinLabel(next)}</button>}<button className="btn !py-1 text-[12.5px]" onClick={meetingNote}><NotebookPen size={14}/>Meeting note</button></div></>
        :<div className="t3">No more meetings today.</div>}</div>
      <div><div className="t3 mb-1 text-[12px] font-medium uppercase tracking-wide">End of day</div>
        <div>{doneToday} done today · {left.length} still due</div>
        {tom&&<div className="t3 mt-0.5">Tomorrow starts with {tom.title} at {hm(tom.start)}</div>}
        {movable.length>0&&<button className="btn mt-1.5 !py-1 text-[12.5px]" onClick={()=>setAsk(true)}><MoonStar size={14}/>Move {movable.length} unfinished to tomorrow</button>}
        {left.length>movable.length&&<div className="t3 mt-0.5 text-[12px]">Repeating tasks stay as they are.</div>}</div>
    </div>
    {ask&&<Confirm yes="Move" msg={`Move ${movable.length} unfinished task${movable.length===1?'':'s'} to tomorrow? You can change any of them later.`} onNo={()=>setAsk(false)} onYes={moveAll}/>}
  </Card>}
