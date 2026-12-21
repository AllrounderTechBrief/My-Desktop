import {useState} from 'react'
import {StickyNote,Plus,Maximize2,ChevronLeft,ChevronRight,X,ListChecks} from 'lucide-react'
import {Empty} from '../components/ui'
import {useApp} from '../lib/store'
import {api,type Note} from '../lib/api'
import {byUpdated,cn} from '../lib/util'
import {toLines,splitLong,isLong,type Line} from '../lib/lines'
const CLS:Record<string,string>={blue:'note-blue',green:'note-green',pink:'note-pink',purple:'note-purple'}
export function NotesWidget(){
  const {notes,go,run,reload,setOpenNote}=useApp();const [txt,setTxt]=useState(''),[id,setId]=useState<string|null>(null)
  const all=[...notes].sort((a,b)=>+b.data.pinned-+a.data.pinned||byUpdated(a,b)),at=Math.max(0,all.findIndex(x=>x.id===id)),n=all[at]
  const upd=(d:Note)=>{setId(n.id);return run(api.save('note',d,n.id)).then(()=>reload('note'))}
  const list=(c:Line[])=>upd({...n.data,checklist:c})
  const addAll=async(l:Line[])=>{if(!l.length)return;if(n)await list([...n.data.checklist,...l]);else{const r=await run(api.save('note',{title:'Quick notes',body:'',checklist:l,tags:[],pinned:false,color:'yellow'} as Note));if(r)setId(r.id);reload('note')}}
  const add=()=>{const l=toLines(txt);setTxt('');addAll(l)}
  const L=n?.data.checklist??[],items=L.filter(c=>!c.head),done=items.filter(c=>c.done).length,messy=L.some(c=>isLong(c.text))||(!!n&&isLong(n.data.body)&&!L.length)
  const tidy=()=>upd({...n.data,body:L.length?n.data.body:'',checklist:L.length?L.flatMap(c=>isLong(c.text)?splitLong(c.text):[c]):splitLong(n.data.body)})
  const step=(d:number)=>setId(all[(at+d+all.length)%all.length].id)
  return <section aria-label="Quick notes" className={cn(CLS[n?.data.color??'']??'note-y','flex h-full min-h-0 flex-col overflow-hidden rounded-2xl px-4 py-3 shadow-lg')}>
    <header className="flex items-center gap-1"><StickyNote size={19} className="mr-1 flex-none"/><h3 className="m-0 min-w-0 flex-1 truncate text-[16px] font-semibold">{n?.data.title||'Quick notes'}</h3>
      {items.length>0&&<span className="mr-1 flex-none rounded-full bg-black/10 px-2 py-0.5 text-[12px] font-medium tabular-nums" title={`${done} of ${items.length} done`}>{done}/{items.length}</span>}
      {all.length>1&&<><button className="ib !h-7 !w-6 !text-inherit" aria-label="Previous note" onClick={()=>step(-1)}><ChevronLeft size={16}/></button><button className="ib !h-7 !w-6 !text-inherit" aria-label="Next note" onClick={()=>step(1)}><ChevronRight size={16}/></button></>}
      {n&&<button className="ib !h-7 !w-7 !text-inherit" aria-label="Open this note" title="Open" onClick={()=>{go('notes');setOpenNote(n.id)}}><Maximize2 size={15}/></button>}
      <button className="ib !h-7 !w-7 !text-inherit" aria-label="New note" title="New note" onClick={async()=>{const r=await run(api.save('note',{title:'',body:'',checklist:[],tags:[],pinned:false,color:'yellow'} as Note));if(r){await reload('note');setId(r.id);go('notes');setOpenNote(r.id)}}}><Plus size={18}/></button></header>
    {messy&&<button className="mt-1.5 flex items-center gap-2 rounded-lg border-0 bg-black/10 px-2.5 py-1.5 text-left text-[13px] font-medium text-inherit hover:bg-black/15" onClick={tidy}><ListChecks size={16}/>Split long text into a list</button>}
    <div className="scroll my-1.5 min-h-0 flex-1 pr-1">{!n?<Empty title="No notes yet" text="Type or paste a list below."/>:<>
      {n.data.body&&<p className="m-0 mb-1.5 text-[14px] leading-snug whitespace-pre-wrap">{n.data.body}</p>}
      {L.map((c,i)=>{const rm=<button className="ib -my-0.5 !h-6 !w-6 flex-none !text-inherit opacity-0 group-hover:opacity-60 focus-visible:opacity-100" aria-label={`Remove ${c.text}`} onClick={()=>list(L.filter((_,j)=>j!==i))}><X size={13}/></button>
        return c.head?<div key={i} className="group mt-2.5 mb-0.5 flex items-center text-[13px] font-bold first:mt-0"><span className="flex-1">{c.text}</span>{rm}</div>
        :<div key={i} className="group flex items-start gap-2.5 border-b border-black/10 py-1.5 text-[14px] leading-snug last:border-0"><label className="flex min-w-0 flex-1 cursor-pointer items-start gap-2.5"><input type="checkbox" className="cb mt-px flex-none" checked={c.done} onChange={e=>list(L.map((x,j)=>j===i?{...x,done:e.target.checked}:x))}/><span className={cn('min-w-0 break-words',c.done&&'line-through opacity-55')}>{c.text}</span></label>{rm}</div>})}
      {done>0&&<button className="mt-1.5 border-0 bg-transparent p-0 text-[12.5px] text-inherit underline underline-offset-2 opacity-75 hover:opacity-100" onClick={()=>list(L.filter(c=>c.head||!c.done))}>Clear {done} done</button>}</>}</div>
    <input className="input !py-1.5 text-[13px]" aria-label="Add note item" placeholder="Add an item, or paste a list" value={txt} onChange={e=>setTxt(e.target.value)} onKeyDown={e=>e.key==='Enter'&&add()}
      onPaste={e=>{const p=e.clipboardData.getData('text/plain');if(/\S\s*\n\s*\S/.test(p)){e.preventDefault();addAll(toLines(txt+p));setTxt('')}else if(!txt&&isLong(p)){e.preventDefault();addAll(splitLong(p))}}}/></section>}
