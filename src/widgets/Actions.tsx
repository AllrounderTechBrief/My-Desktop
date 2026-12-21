import {Mail,CalendarPlus,CheckSquare,StickyNote,Download,HardDrive,Zap} from 'lucide-react'
import {Card} from '../components/ui'
import {useApp} from '../lib/store'
import {api} from '../lib/api'
export function ActionsWidget(){
  const {openNewTask,go,run}=useApp()
  const B=[['New email',Mail,'#ef4444',()=>run(api.open('https://mail.google.com/mail/?view=cm'))],['New event',CalendarPlus,'#0ea5e9',()=>{go('calendar');setTimeout(()=>window.dispatchEvent(new Event('new-event')),60)}],['New task',CheckSquare,'#2563eb',()=>openNewTask()],['New note',StickyNote,'#f59e0b',()=>{go('notes');setTimeout(()=>window.dispatchEvent(new Event('new-note')),60)}],['Downloads',Download,'#10b981',()=>run(api.downloads())],['Search PC',HardDrive,'#8b5cf6',()=>run(api.searchComputer())]] as const
  return <Card title="Quick actions" icon={<Zap size={21} className="text-sky-400"/>} className="h-full"><div className="scroll grid h-full grid-cols-2 content-start gap-2 max-[1300px]:grid-cols-1">{B.map(([l,I,c,f])=><button key={l} className="btn !justify-start !rounded-xl" onClick={f}><I size={18} style={{color:c}}/>{l}</button>)}</div></Card>}
