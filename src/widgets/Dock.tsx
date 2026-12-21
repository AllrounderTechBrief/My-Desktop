import {useEffect,useState} from 'react'
import {Plus,Mic,Sparkles} from 'lucide-react'
import {useApp} from '../lib/store'
import {api,listen} from '../lib/api'
import {SIcon} from '../components/SIcon'
export function DockWidget(){
  const {shortcuts,run,go,settings}=useApp();const l=[...shortcuts].sort((a,b)=>(a.data.order??0)-(b.data.order??0))
  const [wakeOn,setWakeOn]=useState(!!settings.voiceAlwaysListen)
  useEffect(()=>{setWakeOn(!!settings.voiceAlwaysListen)},[settings.voiceAlwaysListen])
  useEffect(()=>{
    api.voiceWakeStatus().then(w=>setWakeOn(w.listening)).catch(()=>{})
    return listen('voice-wake-detected',()=>window.dispatchEvent(new Event('voice-open')))
  },[])
  return <section aria-label="Shortcuts" className="glass scroll flex h-full items-center gap-2.5 !overflow-x-auto !overflow-y-hidden px-3 py-2">
    {l.length===0?<button className="btn" onClick={()=>go('files')}><Plus size={16}/>Add app, folder or link shortcuts</button>:l.map(s=><button key={s.id} className="flex h-[68px] w-[78px] flex-none flex-col items-center justify-center gap-1 rounded-xl border-0 bg-transparent text-[12px] transition hover:-translate-y-0.5 hover:bg-[var(--card3)]" title={`${s.data.name} (${s.data.group})`} onClick={()=>run(api.open(s.data.target))}><SIcon name={s.data.icon} label={s.data.name} size={28}/><span className="w-full truncate px-1 text-center">{s.data.name}</span></button>)}
    {l.length>0&&<button className="ib flex-none" aria-label="Add shortcut" onClick={()=>go('files')}><Plus size={18}/></button>}
    <div className="ml-auto flex flex-none items-center gap-1.5 border-l pl-2" style={{borderColor:'var(--bd)'}}>
      <button className="flex h-[52px] w-[62px] flex-col items-center justify-center gap-0.5 rounded-xl border-0 bg-indigo-600/85 text-[11px] font-medium text-white transition hover:bg-indigo-500 active:scale-95" aria-label="Open Desktop Assistant" title="Open Assistant (Ctrl+J)" onClick={()=>go('assistant')}>
        <Sparkles size={18}/><span>Assistant</span>
      </button>
      <button className={`relative flex h-[52px] w-[60px] flex-col items-center justify-center gap-0.5 rounded-xl border-0 text-[11px] font-medium text-white transition active:scale-95 ${wakeOn?'bg-emerald-600/90 hover:bg-emerald-500':'bg-blue-600/90 hover:bg-blue-500'}`} aria-label="Speak a voice command" title={wakeOn?'Listening for "Hey Hub" · Click or hold to talk':'Click or hold to talk (Ctrl+Shift+Space)'} onClick={()=>window.dispatchEvent(new Event('voice-open'))} onPointerDown={()=>window.dispatchEvent(new Event('voice-ptt-down'))} onPointerUp={()=>window.dispatchEvent(new Event('voice-ptt-up'))}>
        {wakeOn&&<span className="absolute top-1.5 right-1.5 h-2 w-2 rounded-full bg-emerald-200 animate-pulse"/>}
        <Mic size={18}/><span>{wakeOn?'Hey Hub':'Voice'}</span>
      </button>
    </div></section>}
