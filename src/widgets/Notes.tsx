import {useState} from 'react'
import {StickyNote,Plus} from 'lucide-react'
import {Card,Empty} from '../components/ui'
import {useApp} from '../lib/store'
import {api,type Note} from '../lib/api'
import {byUpdated} from '../lib/util'
export function NotesWidget(){
  const {notes,go,run,reload,setOpenNote}=useApp();const [txt,setTxt]=useState('')
  const n=[...notes].sort((a,b)=>+b.data.pinned-+a.data.pinned||byUpdated(a,b))[0]
  const upd=(d:Note)=>run(api.save('note',d,n.id)).then(()=>reload('note'))
  const add=async()=>{const t=txt.trim();if(!t)return;setTxt('');if(n)await upd({...n.data,checklist:[...n.data.checklist,{text:t,done:false}]});else{await run(api.save('note',{title:'Quick notes',body:'',checklist:[{text:t,done:false}],tags:[],pinned:false,color:'yellow'} as Note));reload('note')}}
  return <section aria-label="Quick notes" className="note-y flex h-full min-h-0 flex-col overflow-hidden rounded-2xl px-4 py-3 shadow-lg">
    <header className="flex items-center gap-2"><StickyNote size={20}/><h3 className="m-0 flex-1 truncate text-[16px] font-semibold">{n?.data.title||'Quick notes'}</h3><button className="ib !text-inherit" aria-label="Open notes" onClick={()=>{go('notes');n&&setOpenNote(n.id)}}><Plus size={18}/></button></header>
    <div className="scroll my-1 min-h-0 flex-1">{!n?<Empty title="No notes yet" text="Type below to start a note."/>:<>
      {n.data.checklist.map((c,i)=><label key={i} className="flex items-center gap-2.5 py-1 text-[14px]"><input type="checkbox" className="cb" checked={c.done} onChange={e=>upd({...n.data,checklist:n.data.checklist.map((x,j)=>j===i?{...x,done:e.target.checked}:x)})}/><span className={c.done?'line-through opacity-60':''}>{c.text}</span></label>)}
      {n.data.body&&<p className="m-0 mt-1 whitespace-pre-wrap text-[14px]">{n.data.body.slice(0,300)}</p>}</>}</div>
    <input className="input !py-1.5 text-[13px]" aria-label="Add note item" placeholder="Add an item and press Enter" value={txt} onChange={e=>setTxt(e.target.value)} onKeyDown={e=>e.key==='Enter'&&add()}/></section>}
