import {useEffect,useState} from 'react'
import {Loader2,X,Save,Send,FilePlus} from 'lucide-react'
import {open,save} from '@tauri-apps/plugin-dialog'
import {useApp} from '../lib/store'
import {api,errMsg,type Attached,type AiCfg,type AiReply} from '../lib/api'
import {Drawer} from './ui'

const PNAME:Record<string,string>={groq:'Groq',openrouter:'OpenRouter',ollama:'Ollama (this PC)'}
const TASKS=[['summarise','Summarise'],['rewrite','Rewrite'],['proofread','Proofread'],['extract','Extract key points'],['explain','Explain']] as const
const kb=(n:number)=>n<1048576?`${Math.max(1,Math.round(n/1024))} KB`:`${(n/1048576).toFixed(1)} MB`

export function AttachPanel({onClose}:{onClose:()=>void}){
  const {toast,goSettings}=useApp()
  const [files,setFiles]=useState<Attached[]>([]),[errs,setErrs]=useState<string[]>([])
  const [text,setText]=useState(''),[task,setTask]=useState('summarise'),[ok,setOk]=useState(false)
  const [busy,setBusy]=useState(''),[err,setErr]=useState(''),[out,setOut]=useState<AiReply|null>(null),[cfg,setCfg]=useState<AiCfg|null>(null)
  useEffect(()=>{api.aiStatus().then(setCfg).catch(()=>{})},[])
  const prov=cfg?.order.find(p=>p==='ollama'||cfg.keys[p as 'groq'|'openrouter'])
  const pick=async()=>{
    const sel=await open({multiple:true,filters:[{name:'Text and images',extensions:['txt','md','csv','png','jpg','jpeg','webp']}]})
    const paths=(Array.isArray(sel)?sel:sel?[sel]:[]).filter(p=>!files.some(f=>f.path===p))
    if(!paths.length)return
    setBusy('read');const got:Attached[]=[],bad:string[]=[]
    for(const p of paths){try{got.push(await api.attachRead(p))}catch(e){bad.push(`${p.split(/[\\/]/).pop()}: ${errMsg(e)}`)}}
    const all=[...files,...got];setFiles(all);setErrs(bad);setText(all.map(f=>`[${f.name}]\n${f.text}`).join('\n\n'));setOk(false);setOut(null);setBusy('')
  }
  const remove=(p:string)=>{const all=files.filter(f=>f.path!==p);setFiles(all);setText(all.map(f=>`[${f.name}]\n${f.text}`).join('\n\n'));setOk(false)}
  const send=async()=>{setBusy('ai');setErr('');setOut(null);try{setOut(await api.aiRun(task,text))}catch(e){setErr(errMsg(e))}setBusy('')}
  const saveOut=async()=>{
    if(!out)return
    const p=await save({defaultPath:'AI result.md',filters:[{name:'Markdown',extensions:['md']},{name:'Text',extensions:['txt']}]})
    if(!p)return
    try{const n=await api.attachSave(p,out.text);toast(`Saved and checked (${kb(n)})`,'ok')}catch(e){setErr(errMsg(e))}
  }
  return <Drawer title="Attach files" onClose={onClose}>
    <button className="btn" onClick={pick} disabled={busy==='read'}>{busy==='read'?<Loader2 size={14} className="animate-spin"/>:<FilePlus size={14}/>}Add files</button>
    <p className="t3 mt-1 text-[12px]">TXT, MD, CSV, PNG, JPG, WEBP up to 20 MB. Images are read on this PC with Windows OCR (printed text only). Originals are never changed.</p>
    {files.map(f=><div key={f.path} className="mt-2 flex items-center gap-2 text-[13px]"><span className="flex-1 truncate">{f.name}</span><span className="t3">{f.kind==='image'?'OCR · ':''}{kb(f.size)}</span><button className="ib" aria-label={`Remove ${f.name}`} onClick={()=>remove(f.path)}><X size={14}/></button></div>)}
    {errs.map(e=><p key={e} className="mt-1 text-[12.5px] text-red-400">{e}</p>)}
    {files.length>0&&<>
      <p className="mt-3 mb-1 text-[13px] font-medium">Review the text (you can edit it)</p>
      <textarea className="input h-40" value={text} onChange={e=>{setText(e.target.value);setOk(false)}}/>
      <div className="mt-2 flex flex-wrap gap-1.5">{TASKS.map(([k,l])=><button key={k} className={'chip'+(task===k?' on':'')} onClick={()=>setTask(k)}>{l}</button>)}</div>
      {!cfg?.enabled||!prov?<p className="mt-3 text-[13px]">AI is not set up. <button className="btn !py-1 text-[12.5px]" onClick={()=>goSettings('ai')}>Connect AI</button></p>:<>
        <div className="mt-3 rounded-lg border border-yellow-500/40 bg-yellow-500/10 p-2.5 text-[12.5px]">
          My Desktop Hub will send the text shown above to <b>{PNAME[prov]}</b>{cfg.models[prov]?` (${cfg.models[prov]})`:''} using your key. Review it first. Cancel to keep it on this device.
          <label className="mt-1.5 flex items-center gap-2"><input type="checkbox" checked={ok} onChange={e=>setOk(e.target.checked)}/>I reviewed the text — send it</label>
        </div>
        <button className="btn btn-p mt-2" disabled={!ok||!text.trim()||busy==='ai'} onClick={send}>{busy==='ai'?<Loader2 size={14} className="animate-spin"/>:<Send size={14}/>}Send</button>
      </>}
    </>}
    {err&&<p className="mt-2 text-[12.5px] text-red-400">{err}</p>}
    {out&&<div className="mt-3"><p className="t3 mb-1 text-[12px]">Result from {PNAME[out.provider]??out.provider} · {out.model}</p>
      <textarea className="input h-44" readOnly value={out.text}/>
      <button className="btn mt-2" onClick={saveOut}><Save size={14}/>Save as…</button></div>}
  </Drawer>
}
