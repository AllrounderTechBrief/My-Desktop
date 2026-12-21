import {useEffect,useMemo,useRef,useState} from 'react'
import {Plus,Pin,Trash2,Search,X,StickyNote,Check} from 'lucide-react'
import {useApp} from '../lib/store'
import {api,type Note,type Item} from '../lib/api'
import {Modal,Empty,Confirm} from '../components/ui'
import {byUpdated,cn} from '../lib/util'
import {toLines} from '../lib/lines'
const CL=['yellow','blue','green','pink','purple'] as const
const SW={yellow:'#fde68a',blue:'#bfdbfe',green:'#bbf7d0',pink:'#fbcfe8',purple:'#ddd6fe'}
const cls=(c?:string)=>c==='blue'?'note-blue':c==='green'?'note-green':c==='pink'?'note-pink':c==='purple'?'note-purple':'note-y'
export function Notes(){
  const {notes,run,reload,openNote,setOpenNote}=useApp();const [q,setQ]=useState(''),[tag,setTag]=useState('')
  const create=async()=>{const r=await run(api.save('note',{title:'',body:'',checklist:[],tags:[],pinned:false,color:'yellow'} as Note));if(r){await reload('note');setOpenNote(r.id)}}
  useEffect(()=>{window.addEventListener('new-note',create);return()=>window.removeEventListener('new-note',create)})
  const tags=useMemo(()=>[...new Set(notes.flatMap(n=>n.data.tags))].sort(),[notes])
  const list=notes.filter(n=>(!tag||n.data.tags.includes(tag))&&(!q||(n.data.title+n.data.body+n.data.checklist.map(c=>c.text).join(' ')+n.data.tags.join(' ')).toLowerCase().includes(q.toLowerCase()))).sort((a,b)=>+b.data.pinned-+a.data.pinned||byUpdated(a,b))
  return <div className="flex min-h-0 flex-1 flex-col gap-3 px-6 pb-4 max-[1100px]:px-4">
   <div className="flex flex-none flex-wrap items-center gap-2"><div className="relative min-w-[200px] flex-1"><Search size={16} className="t3 absolute top-2.5 left-3"/><input className="input !pl-9" aria-label="Search notes" placeholder="Search notes" value={q} onChange={e=>setQ(e.target.value)}/></div>{tags.map(t=><button key={t} className={cn('chip',tag===t&&'on')} onClick={()=>setTag(tag===t?'':t)}>#{t}</button>)}<button className="btn btn-p" onClick={create}><Plus size={16}/>New note</button></div>
   <div className="scroll min-h-0 flex-1">{notes.length===0?<div className="glass h-full"><Empty icon={<StickyNote size={32}/>} title="No notes yet" text="Create a note for ideas, lists or anything you want to keep." action={<button className="btn btn-p" onClick={create}>New note</button>}/></div>:list.length===0?<Empty title="No matching notes"/>:
    <div className="grid gap-3" style={{gridTemplateColumns:'repeat(auto-fill,minmax(230px,1fr))'}}>{list.map(n=><button key={n.id} onClick={()=>setOpenNote(n.id)} className={cn(cls(n.data.color),'flex max-h-[260px] min-h-[120px] flex-col gap-1 overflow-hidden rounded-2xl border-0 p-3.5 text-left shadow-lg transition hover:-translate-y-0.5')}>
      <div className="flex items-start gap-1"><b className="flex-1 truncate text-[15px]">{n.data.title||'Untitled'}</b>{n.data.pinned&&<Pin size={14} className="flex-none"/>}</div>
      {n.data.body&&<p className="m-0 line-clamp-4 text-[13px] whitespace-pre-wrap">{n.data.body}</p>}
      {n.data.checklist.slice(0,5).map((c,i)=>c.head?<b key={i} className="mt-1 truncate text-[12.5px]">{c.text}</b>:<div key={i} className="flex items-center gap-1.5 text-[13px]"><span className="grid h-3.5 w-3.5 flex-none place-items-center rounded-[4px] border border-current">{c.done&&<Check size={10}/>}</span><span className={cn('truncate',c.done&&'line-through opacity-60')}>{c.text}</span></div>)}
      {n.data.tags.length>0&&<div className="mt-auto flex flex-wrap gap-1 pt-1">{n.data.tags.map(t=><span key={t} className="rounded-full bg-black/10 px-2 text-[11px]">#{t}</span>)}</div>}</button>)}</div>}</div>
   {openNote&&notes.find(n=>n.id===openNote)&&<NoteEditor key={openNote} item={notes.find(n=>n.id===openNote)!} onClose={()=>setOpenNote(null)}/>}</div>}
function NoteEditor({item,onClose}:{item:Item<Note>;onClose:()=>void}){
  const {run,reload,toast}=useApp();const [d,setD]=useState<Note>(item.data),[del,setDel]=useState(false),[tagTxt,setTagTxt]=useState(''),[st,setSt]=useState<'saved'|'saving'>('saved')
  const ref=useRef(d),dirty=useRef(false),timer=useRef<any>(null),first=useRef(true),gone=useRef(false)
  const flush=async()=>{clearTimeout(timer.current);if(!dirty.current||gone.current)return;dirty.current=false;try{await api.save('note',ref.current,item.id);setSt('saved')}catch(e){toast(String((e as any)?.message??e),'err')}}
  useEffect(()=>{ref.current=d;if(first.current){first.current=false;return}dirty.current=true;setSt('saving');clearTimeout(timer.current);timer.current=setTimeout(flush,500)},[d])
  useEffect(()=>{const h=()=>{flush()};window.addEventListener('beforeunload',h);return()=>{window.removeEventListener('beforeunload',h);const x=ref.current;if(dirty.current&&!gone.current){api.save('note',x,item.id).then(()=>reload('note'))}else if(!gone.current&&!x.title.trim()&&!x.body.trim()&&!x.checklist.length)api.del(item.id).then(()=>reload('note'))}},[])
  const close=async()=>{await flush();onClose();reload('note')}
  const up=(p:Partial<Note>)=>setD(x=>({...x,...p}))
  const addTag=()=>{const t=tagTxt.trim().replace(/^#/,'');if(t&&!d.tags.includes(t))up({tags:[...d.tags,t]});setTagTxt('')}
  return <Modal title={d.title||'Note'} onClose={close} w={560} foot={<><span className="t3 mr-auto text-[12px]">{st==='saving'?'Saving...':'All changes saved'}</span><button className="btn" onClick={()=>up({pinned:!d.pinned})} aria-pressed={d.pinned}><Pin size={15}/>{d.pinned?'Unpin':'Pin'}</button><button className="btn btn-d" onClick={()=>setDel(true)}><Trash2 size={15}/>Delete</button><button className="btn btn-p" onClick={close}>Done</button></>}>
   <div className={cn(cls(d.color),'rounded-xl p-3')}>
   <input className="input mb-2 !text-[16px] !font-semibold" aria-label="Note title" placeholder="Title" value={d.title} onChange={e=>up({title:e.target.value})}/>
   <textarea className="input mb-2" rows={5} aria-label="Note text" placeholder="Write something..." value={d.body} onChange={e=>up({body:e.target.value})}/>
   {d.checklist.map((c,i)=><div key={i} className={cn('mb-1 flex items-start gap-2',c.head&&'mt-3')}><input type="checkbox" className={cn('cb mt-1.5 flex-none',c.head&&'invisible')} aria-label="Done" checked={c.done} onChange={e=>up({checklist:d.checklist.map((x,j)=>j===i?{...x,done:e.target.checked}:x)})}/><textarea rows={1} className={cn('input !py-1 resize-none [field-sizing:content]',c.head&&'!font-bold')} aria-label={c.head?'Heading':'Checklist item'} value={c.text} onChange={e=>up({checklist:d.checklist.map((x,j)=>j===i?{...x,text:e.target.value.replace(/\n/g,' ')}:x)})}
     onKeyDown={e=>{if(e.key==='Enter'){e.preventDefault();up({checklist:[...d.checklist.slice(0,i+1),{text:'',done:false},...d.checklist.slice(i+1)]})}}}
     onPaste={e=>{const p=e.clipboardData.getData('text/plain');if(/\S\s*\n\s*\S/.test(p)){e.preventDefault();const l=toLines(p);up({checklist:[...d.checklist.slice(0,i),...(c.text?[c]:[]),...l,...d.checklist.slice(i+1)]})}}}/><button className="ib" aria-label="Remove item" onClick={()=>up({checklist:d.checklist.filter((_,j)=>j!==i)})}><X size={15}/></button></div>)}
   <button className="btn !bg-transparent" onClick={()=>up({checklist:[...d.checklist,{text:'',done:false}]})}><Plus size={14}/>Add item</button>
   <button className="btn !bg-transparent" onClick={()=>up({checklist:[...d.checklist,{text:'',done:false,head:true}]})}><Plus size={14}/>Add heading</button>
   <div className="mt-2 flex flex-wrap items-center gap-1.5">{d.tags.map(t=><span key={t} className="inline-flex items-center gap-1 rounded-full bg-black/10 px-2 py-0.5 text-[12px]">#{t}<button className="border-0 bg-transparent p-0" aria-label={`Remove tag ${t}`} onClick={()=>up({tags:d.tags.filter(x=>x!==t)})}><X size={12}/></button></span>)}<input className="input !w-[120px] !py-1 text-[12px]" aria-label="Add tag" placeholder="add tag, Enter" value={tagTxt} onChange={e=>setTagTxt(e.target.value)} onKeyDown={e=>{if(e.key==='Enter'||e.key===','){e.preventDefault();addTag()}}}/></div>
   <div className="mt-3 flex gap-2" role="radiogroup" aria-label="Note colour">{CL.map(c=><button key={c} role="radio" aria-checked={(d.color??'yellow')===c} aria-label={c} className="h-6 w-6 rounded-full border-2" style={{background:SW[c],borderColor:(d.color??'yellow')===c?'#1c1917':'rgba(0,0,0,.2)'}} onClick={()=>up({color:c})}/>)}</div></div>
   {del&&<Confirm msg="Delete this note? This cannot be undone." onNo={()=>setDel(false)} onYes={async()=>{gone.current=true;clearTimeout(timer.current);await run(api.del(item.id));await reload('note');onClose()}}/>}</Modal>}
