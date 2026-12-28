import {useEffect,useState} from 'react'
import {Loader2,X,Save,Send,FilePlus} from 'lucide-react'
import {open,save} from '@tauri-apps/plugin-dialog'
import {useApp} from '../lib/store'
import {api,errMsg,type Attached,type AiCfg,type AiReply} from '../lib/api'
import {Drawer} from './ui'

const PNAME:Record<string,string>={groq:'Groq',openrouter:'OpenRouter',ollama:'Ollama (this PC)'}
const TASKS=[['summarise','Summarise'],['rewrite','Rewrite'],['proofread','Proofread'],['extract','Extract key points'],['explain','Explain']] as const
const NOTICE=1
const kb=(n:number)=>n<1048576?`${Math.max(1,Math.round(n/1024))} KB`:`${(n/1048576).toFixed(1)} MB`

export function AttachPanel({onClose}:{onClose:()=>void}){
  const {toast,goSettings,settings,set}=useApp()
  const [files,setFiles]=useState<Attached[]>([]),[errs,setErrs]=useState<string[]>([])
  const [text,setText]=useState(''),[task,setTask]=useState('summarise'),[showP,setShowP]=useState(false)
  const [busy,setBusy]=useState(''),[err,setErr]=useState(''),[out,setOut]=useState<AiReply|null>(null),[cfg,setCfg]=useState<AiCfg|null>(null)
  useEffect(()=>{api.aiStatus().then(setCfg).catch(()=>{})},[])
  const prov=cfg?.order.find(p=>p==='ollama'||cfg.keys[p as 'groq'|'openrouter'])
  const backup=prov==='groq'&&!!cfg?.keys.openrouter,notice=backup?NOTICE+1:NOTICE
  const cc=settings.cloudConsent as {on?:boolean;provider?:string;model?:string;notice?:number}|undefined
  const consent=prov==='ollama'||!!(prov&&cc?.on&&cc.provider===prov&&cc.model===(cfg?.models[prov]||'auto')&&cc.notice===notice)
  const pick=async()=>{
    const sel=await open({multiple:true,filters:[{name:'Documents and images',extensions:['pdf','docx','xlsx','pptx','txt','md','csv','png','jpg','jpeg','webp']}]})
    const paths=(Array.isArray(sel)?sel:sel?[sel]:[]).filter(p=>!files.some(f=>f.path===p))
    if(!paths.length)return
    setBusy('read');const got:Attached[]=[],bad:string[]=[]
    for(const p of paths){try{got.push(await api.attachRead(p))}catch(e){bad.push(`${p.split(/[\\/]/).pop()}: ${errMsg(e)}`)}}
    const all=[...files,...got];setFiles(all);setErrs(bad);setText(all.map(f=>`[${f.name}]\n${f.text}`).join('\n\n'));setOut(null);setBusy('')
  }
  const remove=(p:string)=>{const all=files.filter(f=>f.path!==p);setFiles(all);setText(all.map(f=>`[${f.name}]\n${f.text}`).join('\n\n'))}
  const send=async()=>{if(!consent)return;setBusy('ai');setErr('');setOut(null);try{setOut(await api.aiRun(task,text))}catch(e){setErr(errMsg(e))}setBusy('')}
  const saveOut=async()=>{
    if(!out)return
    const p=await save({defaultPath:'AI result.md',filters:[{name:'Markdown',extensions:['md']},{name:'Text',extensions:['txt']}]})
    if(!p)return
    try{const n=await api.attachSave(p,out.text);toast(`Saved and checked (${kb(n)})`,'ok')}catch(e){setErr(errMsg(e))}
  }
  return <Drawer title="Attach files · AI (Beta)" onClose={onClose}>
    <button className="btn" onClick={pick} disabled={busy==='read'}>{busy==='read'?<Loader2 size={14} className="animate-spin"/>:<FilePlus size={14}/>}Add files</button>
    <p className="t3 mt-1 text-[12px]">TXT, MD, CSV, PNG, JPG, WEBP up to 20 MB. Images are read on this PC with Windows OCR (printed text only). Originals are never changed.</p>
    {files.map(f=><div key={f.path} className="mt-2 flex items-center gap-2 text-[13px]"><span className="flex-1 truncate">{f.name}</span><span className="t3">{f.kind==='image'?'OCR · ':''}{kb(f.size)}</span><button className="ib" aria-label={`Remove ${f.name}`} onClick={()=>remove(f.path)}><X size={14}/></button></div>)}
    {errs.map(e=><p key={e} className="mt-1 text-[12.5px] text-red-400">{e}</p>)}
    {files.length>0&&<>
      <p className="mt-3 mb-1 text-[13px] font-medium">Review the text (you can edit it)</p>
      <textarea className="input h-40" value={text} onChange={e=>{setText(e.target.value)}}/>
      <div className="mt-2 flex flex-wrap gap-1.5">{TASKS.map(([k,l])=><button key={k} className={'chip'+(task===k?' on':'')} onClick={()=>setTask(k)}>{l}</button>)}</div>
      {!cfg?.enabled||!prov?<p className="mt-3 text-[13px]">AI is not set up. <button className="btn !py-1 text-[12.5px]" onClick={()=>goSettings('ai')}>Connect AI</button></p>:<>
        {consent?<div className="mt-3 flex flex-wrap items-center gap-2 text-[12.5px]"><span className="chip on">Cloud AI enabled · {PNAME[prov]}</span><button className="btn !py-1 text-[12.5px]" onClick={()=>setShowP(v=>!v)}>Details</button><button className="btn !py-1 text-[12.5px]" onClick={()=>set('cloudConsent',{...(settings.cloudConsent as object),on:false,at:new Date().toISOString()})}>Turn off Cloud AI</button></div>
        :<div className="mt-3 rounded-lg border border-yellow-500/40 bg-yellow-500/10 p-3 text-[12.5px]">
          <b className="text-[14px]">Enable Cloud AI in WorkDesk?</b>
          <p className="mt-1">When you use Cloud AI, WorkDesk sends the AI instructions you submit and the content you choose to process to your configured AI service. This may include selected text, document text extracted locally, OCR text from images, and any additional context you explicitly ask WorkDesk to include.</p>
          <p className="mt-1">Your configured provider is {PNAME[prov]}{cfg.models[prov]?` (${cfg.models[prov]})`:''}.{prov==='openrouter'?' OpenRouter may forward requests to a downstream AI model provider. Their retention, processing and model-training practices can differ.':''}{backup?' If Groq’s limit is reached, the same text goes to OpenRouter instead, because you saved an OpenRouter key. Its free models may keep or train on it.':''}</p>
          <p className="mt-1">WorkDesk does not automatically upload your entire PC, folders, documents or screenshots. You can turn Cloud AI off at any time. Local features remain available.</p>
          <div className="mt-2 flex flex-wrap gap-2"><button className="btn btn-p !py-1 text-[12.5px]" onClick={()=>set('cloudConsent',{on:true,provider:prov,model:cfg.models[prov]||'auto',scope:'text you send from this panel',notice,at:new Date().toISOString()})}>Enable Cloud AI</button><button className="btn !py-1 text-[12.5px]" onClick={onClose}>Keep AI local only</button><button className="btn !py-1 text-[12.5px]" onClick={()=>setShowP(v=>!v)}>Privacy details</button></div>
        </div>}
        {showP&&<div className="mt-2 rounded-lg border border-white/10 p-2.5 text-[12px] t2">Leaves this PC: only the text in the box above plus the task name, sent with your key to {PNAME[prov]}. Stays local: your files, OCR, file reading, previews, keys (kept in Windows Credential Manager). Provider policies: <a className="underline" href={prov==='groq'?'https://groq.com/privacy-policy/':'https://openrouter.ai/privacy'} target="_blank" rel="noreferrer">{PNAME[prov]} privacy</a>. Retention and training depend on the provider and, for OpenRouter, the model it routes to; WorkDesk cannot guarantee zero retention.</div>}
        <button className="btn btn-p mt-2" disabled={!consent||!text.trim()||busy==='ai'} onClick={send}>{busy==='ai'?<Loader2 size={14} className="animate-spin"/>:<Send size={14}/>}Send</button>
      </>}
    </>}
    {err&&<p className="mt-2 text-[12.5px] text-red-400">{err}</p>}
    {out&&<div className="mt-3"><p className="t3 mb-1 text-[12px]">Result from {PNAME[out.provider]??out.provider} · {out.model}</p>
      <textarea className="input h-44" readOnly value={out.text}/>
      <button className="btn mt-2" onClick={saveOut}><Save size={14}/>Save as…</button></div>}
  </Drawer>
}
