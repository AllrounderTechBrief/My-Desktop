import {Plus,ArrowRight,CheckSquare} from 'lucide-react'
import {Card,Empty} from '../components/ui'
import {TaskRow} from '../components/TaskRow'
import {useApp} from '../lib/store'
import {dueDate,isSnoozed} from '../lib/util'
export function TasksWidget(){
  const {tasks,go,openNewTask}=useApp();const open=tasks.filter(t=>!t.data.done&&!isSnoozed(t.data)).sort((a,b)=>(+(dueDate(a.data)??8e15))-(+(dueDate(b.data)??8e15)))
  return <Card title="Tasks" icon={<CheckSquare size={22} className="text-blue-400"/>} className="h-full" actions={<button className="ib" aria-label="New task" onClick={()=>openNewTask()}><Plus size={18}/></button>}>
    <div className="flex h-full flex-col"><div className="scroll min-h-0 flex-1">{open.length===0?<Empty icon={<CheckSquare size={28}/>} title={tasks.length?'All caught up':'No tasks yet'} text={tasks.length?'Nothing open right now.':'Add one with the + button or press Ctrl+N.'}/>:open.slice(0,12).map(t=><TaskRow key={t.id} it={t} compact/>)}</div>
      <button className="t2 mt-1 flex items-center justify-end gap-1.5 border-0 bg-transparent text-[13px]" onClick={()=>go('tasks')}>All tasks ({open.length}) <ArrowRight size={15}/></button></div></Card>}
