import {Plus} from 'lucide-react'
import {useApp} from '../lib/store'
import {api} from '../lib/api'
import {SIcon} from '../components/SIcon'
export function DockWidget(){
  const {shortcuts,run,go}=useApp();const l=[...shortcuts].sort((a,b)=>(a.data.order??0)-(b.data.order??0))
  return <section aria-label="Shortcuts" className="glass scroll flex h-full items-center gap-2.5 !overflow-x-auto !overflow-y-hidden px-3 py-2">
    {l.length===0?<button className="btn" onClick={()=>go('files')}><Plus size={16}/>Add app, folder or link shortcuts</button>:l.map(s=><button key={s.id} className="flex h-[68px] w-[78px] flex-none flex-col items-center justify-center gap-1 rounded-xl border-0 bg-transparent text-[12px] transition hover:-translate-y-0.5 hover:bg-[var(--card3)]" title={`${s.data.name} (${s.data.group})`} onClick={()=>run(api.open(s.data.target))}><SIcon name={s.data.icon} label={s.data.name} size={28}/><span className="w-full truncate px-1 text-center">{s.data.name}</span></button>)}
    {l.length>0&&<button className="ib flex-none" aria-label="Add shortcut" onClick={()=>go('files')}><Plus size={18}/></button>}</section>}
