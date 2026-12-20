import {useCallback,useEffect,useRef,useState} from 'react'
import {Globe,Plus,RefreshCw,Trash2} from 'lucide-react'
import {Card,Empty,Modal,Field} from '../components/ui'
import {useApp} from '../lib/store'
import {api} from '../lib/api'
export interface Site{name:string;url:string}
interface State{status:number;ms:number;error?:string;noframe?:boolean}
const PRIVATE=[401,403,429]
export const look=(s?:State)=>!s?{c:'bg-slate-400',t:'Checking...',bad:false}:PRIVATE.includes(s.status)?{c:'bg-sky-400',t:'Answers, private page',bad:false}:s.status>=200&&s.status<400?{c:'bg-emerald-400',t:'Live',bad:false}:{c:'bg-red-500',t:s.status?`Down (error ${s.status})`:s.error||'Cannot reach it',bad:true}
export function parseSites(text:string):Site[]{
  const out:Site[]=[]
  for(const line of text.split(/\r?\n/)){const m=line.match(/https?:\/\/[^\s|]+\.[^\s|]+/i);if(!m)continue
    const name=line.slice(0,m.index).replace(/[\s|:,-]+$/,'').trim()||m[0].replace(/^https?:\/\/(www\.)?/i,'').split('/')[0]
    if(!out.some(x=>x.url===m[0]))out.push({name,url:m[0]})}
  return out}
export function useSites(){
  const {settings,set}=useApp();const sites:Site[]=Array.isArray(settings.sites)?settings.sites as Site[]:[]
  const [st,setSt]=useState<Record<string,State>>({}),[busy,setBusy]=useState(false)
  const key=sites.map(s=>s.url).join('\n');const turn=useRef(0)
  const check=useCallback(async()=>{const urls=key?key.split('\n'):[];if(!urls.length)return;const me=++turn.current;setBusy(true)
    await Promise.all(urls.map(async u=>{let r:State;try{r=await api.siteCheck(u)}catch{r={status:0,ms:0,error:'Cannot check it'}}if(me===turn.current)setSt(x=>({...x,[u]:r}))}))
    if(me===turn.current)setBusy(false)},[key])
  useEffect(()=>{check();const t=setInterval(check,300000);return()=>{clearInterval(t);turn.current++}},[check])
  const merge=(l:Site[])=>{const urls=new Set(l.map(x=>x.url));set('sites',[...sites.filter(s=>!urls.has(s.url)),...l])}
  const down=sites.filter(s=>st[s.url]&&look(st[s.url]).bad).length,done=sites.length>0&&sites.every(s=>st[s.url])
  return {sites,st,busy,check,merge,drop:(u:string)=>set('sites',sites.filter(x=>x.url!==u)),chip:done?(down?`${down} down`:'All live'):''}}
export function AddSites({onClose,onAdd}:{onClose:()=>void;onAdd:(l:Site[])=>void}){
  const {toast}=useApp();const [text,setText]=useState('')
  const save=()=>{const l=parseSites(text);if(!l.length)return toast('Paste at least one address starting with https://','err');onAdd(l);onClose()}
  return <Modal title="Add websites" onClose={onClose} w={520} foot={<button className="btn btn-p" onClick={save}>Add</button>}><Field label="One per line: name, then address. You can paste a whole list."><textarea className="input" rows={9} style={{height:200,resize:'vertical'}} placeholder={'My shop  https://example.com\nMy blog  https://example.org'} value={text} onChange={e=>setText(e.target.value)}/></Field></Modal>}
export function SitesWidget(){
  const {run,go}=useApp();const {sites,st,busy,check,merge,drop,chip}=useSites();const [add,setAdd]=useState(false)
  return <Card title="My websites" icon={<Globe size={21} className="text-emerald-400"/>} className="h-full" actions={<>{chip&&<span className="chip" role="status">{chip}</span>}{sites.length>0&&<button className="t2 border-0 bg-transparent text-[12px] underline" onClick={()=>go('sites')}>Open tabs</button>}<button className="ib" aria-label="Check all websites now" title="Check now" disabled={busy} onClick={check}><RefreshCw size={16} className={busy?'animate-spin':''}/></button><button className="ib" aria-label="Add websites" title="Add websites" onClick={()=>setAdd(true)}><Plus size={18}/></button></>}>
   <div className="scroll h-full">{sites.length===0?<Empty title="No websites yet" text="Add your sites and see at a glance if they are live." action={<button className="btn btn-p" onClick={()=>setAdd(true)}>Add websites</button>}/>:sites.map(s=>{const v=look(st[s.url]);return <div key={s.url} className="row group"><span className={`h-2.5 w-2.5 flex-none rounded-full ${v.c}`} aria-hidden/><button className="min-w-0 flex-1 border-0 bg-transparent p-0 text-left text-inherit" title={`Open ${s.url}`} onClick={()=>run(api.open(s.url))}><div className="truncate">{s.name}</div><div className="t3 truncate text-[12px]">{v.t}</div></button><button className="ib opacity-0 group-hover:opacity-100 focus:opacity-100" aria-label={`Remove ${s.name}`} onClick={()=>drop(s.url)}><Trash2 size={15}/></button></div>})}</div>
   {add&&<AddSites onClose={()=>setAdd(false)} onAdd={merge}/>}</Card>}
