import {useState} from 'react'
import {ExternalLink,Globe,Plus,RefreshCw,Trash2} from 'lucide-react'
import {Empty} from '../components/ui'
import {useApp} from '../lib/store'
import {api} from '../lib/api'
import {cn} from '../lib/util'
import {AddSites,look,useSites} from '../widgets/Sites'
export function SitesPage(){
  const {run}=useApp();const {sites,st,busy,check,merge,drop,chip}=useSites();const [sel,setSel]=useState(''),[add,setAdd]=useState(false),[n,setN]=useState(0)
  const cur=sites.find(s=>s.url===sel)??sites[0];const state=cur&&st[cur.url];const v=look(state)
  const open=()=>cur&&run(api.open(cur.url))
  const outside=!!cur&&(/^https?:\/\/([^/]+\.)?claude\.ai\//i.test(cur.url)||/^http:/i.test(cur.url)||!!state?.noframe)
  return <div className="flex min-h-0 flex-1 flex-col gap-3 px-6 pt-1 pb-4 max-[1100px]:px-4">
   <div className="flex flex-none items-start gap-2"><div role="tablist" aria-label="My websites" className="flex min-w-0 flex-1 flex-wrap gap-1.5">{sites.map(s=>{const l=look(st[s.url]);return <button key={s.url} role="tab" aria-selected={s===cur} title={`${s.name}: ${l.t}`} className={cn('solid flex items-center gap-2 !rounded-lg px-3 py-1.5 text-[13.5px]',s===cur&&'!bg-blue-600 !text-white')} onClick={()=>setSel(s.url)}><span className={`h-2.5 w-2.5 flex-none rounded-full ${l.c}`} aria-hidden/>{s.name}</button>})}</div>
    {chip&&<span className="chip mt-1 flex-none" role="status">{chip}</span>}<button className="btn flex-none" onClick={()=>setAdd(true)}><Plus size={16}/>Add</button></div>
   {!cur?<div className="glass"><Empty icon={<Globe size={32}/>} title="No websites yet" text="Add your sites to see them here, one tab each." action={<button className="btn btn-p" onClick={()=>setAdd(true)}>Add websites</button>}/></div>:
   <div className="glass flex min-h-0 flex-1 flex-col overflow-hidden"><div className="flex flex-none items-center gap-2 px-3 py-2 text-[13px]"><span className={`h-2.5 w-2.5 flex-none rounded-full ${v.c}`} aria-hidden/><span className="flex-none font-medium">{v.t}</span><span className="t3 min-w-0 flex-1 truncate">{cur.url}</span>
     <button className="ib" aria-label="Reload this page" title="Reload" disabled={busy} onClick={()=>{setN(x=>x+1);check()}}><RefreshCw size={16} className={busy?'animate-spin':''}/></button><button className="btn" onClick={open}><ExternalLink size={15}/>Open in browser</button><button className="ib" aria-label={`Remove ${cur.name} from my list`} title="Remove from my list" onClick={()=>drop(cur.url)}><Trash2 size={15}/></button></div>
    {outside?<div className="grid min-h-0 flex-1 place-items-center"><Empty icon={<ExternalLink size={32}/>} title={cur.name} text="This site does not allow its pages to be shown inside other apps." action={<button className="btn btn-p" onClick={open}>Open in browser</button>}/></div>
     :v.bad?<div className="grid min-h-0 flex-1 place-items-center"><Empty icon={<Globe size={32}/>} title={v.t} text="The page did not load correctly at the last check." action={<button className="btn btn-p" onClick={check}>Check again</button>}/></div>
     :<iframe key={cur.url+n} src={cur.url} title={cur.name} className="min-h-0 w-full flex-1 border-0 bg-white" sandbox="allow-scripts allow-same-origin allow-forms" referrerPolicy="no-referrer"/>}</div>}
   {add&&<AddSites onClose={()=>setAdd(false)} onAdd={merge}/>}</div>}
