import {useEffect,useState} from 'react'
import {Trash2,BellOff} from 'lucide-react'
import {Drawer,Field,Confirm} from './ui'
import {useApp} from '../lib/store'
import {api,type Task} from '../lib/api'
import {dueDate,ymd,hhmm,makeDue,parseQuick,addDays,sod,COLORS} from '../lib/util'
export function TaskEditor(){const {editTask}=useApp();return editTask?<Inner key={editTask}/>:null}
function Inner(){
  const {editTask,setEditTask,tasks,cats,run,reload,newTaskText,toast}=useApp();const isNew=editTask==='new';const cur=tasks.find(t=>t.id===editTask)
  const close=()=>setEditTask(null)
  const init=():Task=>{if(cur)return cur.data;const p=parseQuick(newTaskText);return{title:newTaskText?p.title:'',due:p.due,hasTime:p.hasTime,priority:p.priority,category:p.category,recur:p.recur,done:false}}
  const [t,setT]=useState<Task>(init)
  const d=dueDate(t);const [date,setDate]=useState(d?ymd(d):''),[time,setTime]=useState(d&&t.hasTime?hhmm(d):''),[del,setDel]=useState(false),[newCat,setNewCat]=useState('')
  useEffect(()=>{if(!isNew&&!cur&&editTask)close()},[tasks])
  if(!editTask||(!isNew&&!cur))return null
  const save=async()=>{if(!t.title.trim()){toast('Please give the task a title','err');return}
    const p=isNew&&!date?parseQuick(t.title):null,pd=p?.due?dueDate({...t,due:p.due,hasTime:p.hasTime}):null
    const mk=pd?makeDue(ymd(pd),p!.hasTime?hhmm(pd):null):makeDue(date,time||null);const cat=(newCat.trim()||t.category||p?.category||'').trim()
    if(cat&&!cats.find(c=>c.data.name===cat))await run(api.save('category',{name:cat,color:COLORS[cats.length%COLORS.length]}))
    const r=await run(api.save('task',{...t,...(p?{title:p.title,priority:p.priority==='M'?t.priority:p.priority,recur:t.recur??p.recur}:{title:t.title.trim()}),due:mk.due,hasTime:mk.hasTime,category:cat||undefined},cur?.id));if(r){reload();close()}}
  const snooze=(until:Date|null)=>setT({...t,snoozeUntil:until?until.toISOString():null})
  const tom9=new Date(sod(addDays(new Date(),1)).getTime()+9*36e5)
  return <Drawer title={isNew?'New task':'Edit task'} onClose={close} foot={<>{cur?<button className="btn btn-d" onClick={()=>setDel(true)}><Trash2 size={15}/>Delete</button>:<span/>}<span className="flex gap-2"><button className="btn" onClick={close}>Cancel</button><button className="btn btn-p" onClick={save}>Save</button></span></>}>
    <Field label="Title"><input className="input" autoFocus placeholder={isNew?"Call the bank tomorrow 5pm !high #work":undefined} value={t.title} onChange={e=>setT({...t,title:e.target.value})} onKeyDown={e=>e.key==='Enter'&&save()}/></Field>
    <Field label="Notes"><textarea className="input" rows={3} value={t.notes??''} onChange={e=>setT({...t,notes:e.target.value})}/></Field>
    <div className="grid grid-cols-2 gap-3"><Field label="Due date"><input type="date" className="input" value={date} onChange={e=>setDate(e.target.value)}/></Field><Field label="Time (optional)"><input type="time" className="input" value={time} disabled={!date} onChange={e=>setTime(e.target.value)}/></Field></div>
    {date&&<button className="t2 mb-3 border-0 bg-transparent p-0 text-[12px] underline" onClick={()=>{setDate('');setTime('')}}>Clear due date</button>}
    <div className="grid grid-cols-2 gap-3"><Field label="Priority"><select className="input" value={t.priority} onChange={e=>setT({...t,priority:e.target.value as any})}><option value="H">High</option><option value="M">Medium</option><option value="L">Low</option></select></Field>
    <Field label="Repeat"><select className="input" value={t.recur??''} onChange={e=>setT({...t,recur:(e.target.value||null) as any})}><option value="">Does not repeat</option><option value="daily">Daily</option><option value="weekly">Weekly</option><option value="monthly">Monthly</option></select></Field></div>
    {t.recur&&!date&&<p className="mt-0 text-[12px] text-amber-400">Repeating tasks need a due date.</p>}
    <Field label="Category"><div className="flex gap-2"><select className="input" value={t.category??''} onChange={e=>setT({...t,category:e.target.value||undefined})}><option value="">None</option>{cats.map(c=><option key={c.id}>{c.data.name}</option>)}</select><input className="input" placeholder="or new..." value={newCat} onChange={e=>setNewCat(e.target.value)}/></div></Field>
    <Field label="Snooze (hides from dashboard until then)"><div className="flex flex-wrap items-center gap-2"><button className="btn" onClick={()=>snooze(new Date(Date.now()+36e5))}>1 hour</button><button className="btn" onClick={()=>snooze(tom9)}>Tomorrow 9:00</button><button className="btn" onClick={()=>snooze(addDays(new Date(),7))}>Next week</button>{t.snoozeUntil&&<><span className="t2 inline-flex items-center gap-1 text-[12px]"><BellOff size={13}/>until {new Date(t.snoozeUntil).toLocaleString()}</span><button className="btn" onClick={()=>snooze(null)}>Clear</button></>}</div></Field>
    {cur&&<label className="flex items-center gap-2"><input type="checkbox" className="cb" checked={t.done} onChange={e=>setT({...t,done:e.target.checked})}/>Completed</label>}
    {del&&cur&&<Confirm msg={`Delete "${cur.data.title}"? This cannot be undone.`} onNo={()=>setDel(false)} onYes={async()=>{await run(api.del(cur.id));reload('task');close()}}/>}
  </Drawer>}
