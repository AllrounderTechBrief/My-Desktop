import {Repeat,BellOff} from 'lucide-react'
import {useApp} from '../lib/store'
import type {Item,Task} from '../lib/api'
import {fmtDue,isOverdue,isSnoozed,cn} from '../lib/util'
import {Pri} from './ui'
export function TaskRow({it,compact,showDue=true}:{it:Item<Task>;compact?:boolean;showDue?:boolean}){
  const {run,setEditTask,reload,cats}=useApp();const t=it.data;const od=isOverdue(t),cat=cats.find(c=>c.data.name===t.category)
  return <div className="row group">
    <input type="checkbox" className="cb" checked={t.done} aria-label={`Mark "${t.title}" ${t.done?'not done':'done'}`} onChange={e=>run(api_complete(it.id,e.target.checked)).then(()=>reload('task'))}/>
    <button className="min-w-0 flex-1 border-0 bg-transparent p-0 text-left" onClick={()=>setEditTask(it.id)}>
      <div className={cn('truncate',t.done&&'t3 line-through')}>{t.title}</div>
      {!compact&&(showDue&&t.due||t.category)&&<div className="t3 flex items-center gap-2 text-[12px]">{showDue&&t.due&&<span className={od?'text-red-400 font-medium':''}>{fmtDue(t)}</span>}{t.recur&&<Repeat size={11}/>}{isSnoozed(t)&&<BellOff size={11}/>}{t.category&&<span className="inline-flex items-center gap-1"><i className="h-2 w-2 rounded-full" style={{background:cat?.data.color??'#94a3b8'}}/>{t.category}</span>}</div>}
    </button>
    {(!compact||t.priority!=='M')&&!t.done&&<Pri p={t.priority}/>}
  </div>}
import {api} from '../lib/api'
const api_complete=(id:string,d:boolean)=>api.complete(id,d)
