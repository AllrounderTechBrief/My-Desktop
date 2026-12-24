import {useEffect,useMemo,useState} from 'react'
import {Package,ChevronDown,ChevronRight,Store,Globe,ExternalLink,X,KeyRound,CheckCircle2} from 'lucide-react'
import {useApp} from '../lib/store'
import {api,listen,errMsg,type TkApp,type TkCatalog,type TkDetect,type TkProgress} from '../lib/api'

const PRESETS:[string,string[]][]=[['Home & Office Starter',['onlyoffice','sumatrapdf','peazip','vlc']],['Power User Pack',['windirstat','notepadpp','powertoys','keepassxc']],['Creator Pack',['obs','handbrake','gimp','inkscape','sharex']]]
const ST:Record<string,[string,string]>={queued:['Waiting','#64748b'],running:['Installing…','#2563eb'],installed:['Installed','#059669'],already_installed:['Already installed','#0891b2'],failed:['Failed','#dc2626'],cancelled:['Cancelled','#64748b']}
const Pill=({t,c='#1d4ed8'}:{t:string;c?:string})=><span className="rounded-full px-2 py-0.5 text-[11px] font-semibold whitespace-nowrap" style={{background:c+'22',color:c,border:`1px solid ${c}55`}}>{t}</span>

export function ToolkitView({onSkip}:{onSkip?:()=>void}){
  const {toast}=useApp()
  const [cat,setCat]=useState<TkCatalog|null>(null),[det,setDet]=useState<TkDetect|null>(null),[sel,setSel]=useState<Set<string>>(new Set()),[office,setOffice]=useState<string|null>(null)
  const [open,setOpen]=useState<Record<string,boolean>>({}),[confirm,setConfirm]=useState(false),[run,setRun]=useState<{ids:string[];st:Record<string,string>;log:string[];done:boolean}|null>(null)
  const [ai,setAi]=useState({groq:false,openrouter:false}),[keys,setKeys]=useState({groq:'',openrouter:''})
  const detect=()=>api.tkDetect().then(d=>{setDet(d);if(d.msOfficeDetected)setOffice(o=>o??'msoffice')}).catch(e=>toast(errMsg(e),'err'))
  useEffect(()=>{if(import.meta.env.VITE_DEMO)return;api.tkCatalog().then(c=>{setCat(c);setOpen(Object.fromEntries(c.categories.map(k=>[k.id,!k.collapsed])))}).catch(e=>toast(errMsg(e),'err'));detect();api.tkAiConfigured().then(setAi).catch(()=>{})},[])
  useEffect(()=>listen('toolkit-progress',(p:TkProgress)=>setRun(r=>{if(!r)return r;if(p.done){detect();return {...r,done:true}}const st=p.appId&&p.status?{...r.st,[p.appId]:p.status}:r.st;const log=p.line?[...r.log,`${p.appId}: ${p.line}`].slice(-400):r.log;return {...r,st,log}})),[])
  const inst=useMemo(()=>new Set(det?.installedIds??[]),[det])
  if(import.meta.env.VITE_DEMO)return <p className="t2">App Toolkit is available in the Windows app.</p>
  if(!cat)return <p className="t2">Loading…</p>
  const byId=(id:string)=>cat.apps.find(a=>a.id===id)
  const can=(a:TkApp)=>a.kind==='winget'&&!inst.has(a.id)
  const toggle=(id:string)=>setSel(s=>{const n=new Set(s);n.has(id)?n.delete(id):n.add(id);return n})
  const queue=[...sel,...(office&&office!=='msoffice'?[office]:[])].filter(id=>{const a=byId(id);return a&&can(a)})
  const preset=(ids:string[])=>{const n=new Set(sel);ids.forEach(id=>{const a=byId(id);if(!a||!can(a))return;if(a.category==='office'){if(!office)setOffice(id)}else n.add(id)});setSel(n)}
  const start=async()=>{setConfirm(false);setRun({ids:queue,st:Object.fromEntries(queue.map(i=>[i,'queued'])),log:[],done:false});try{await api.tkInstall(queue)}catch(e){toast(errMsg(e),'err');setRun(null)}}
  const finished=run?run.ids.filter(i=>!['queued','running'].includes(run.st[i])).length:0
  const busy=!!run&&!run.done
  const saveKey=async(p:'groq'|'openrouter',k:string|null)=>{try{await api.tkAiKeySet(p,k);setKeys(s=>({...s,[p]:''}));setAi(await api.tkAiConfigured());toast(k?'Key saved in Windows Credential Manager':'Key removed','ok')}catch(e){toast(errMsg(e),'err')}}

  const row=(a:TkApp)=>{
    const has=inst.has(a.id),single=cat.categories.find(k=>k.id===a.category)?.mode==='single'
    return <div key={a.id} className="glass mb-2 flex flex-wrap items-start gap-3 p-3">
     {a.kind==='winget'&&<input type={single?'radio':'checkbox'} name={single?a.category:undefined} className="mt-1 h-4 w-4 accent-blue-600" aria-label={a.name} disabled={has||busy||!det?.wingetAvailable} checked={single?office===a.id:sel.has(a.id)} onChange={()=>single?setOffice(a.id):toggle(a.id)}/>}
     <div className="min-w-[200px] flex-1">
      <div className="flex flex-wrap items-center gap-1.5"><b className="text-[14.5px]">{a.name}</b>{a.osiApproved&&<Pill t={a.license}/>}{a.kind==='companion'&&<Pill t="Optional first-party companion app" c="#0891b2"/>}{a.kind==='download'&&<Pill t="Beta · by The Streamic" c="#e11d48"/>}{has&&<Pill t="Already installed" c="#059669"/>}{a.rating!==null&&<Pill t={`★ ${a.rating} · Microsoft Store`} c="#b45309"/>}{run?.st[a.id]&&<Pill t={ST[run.st[a.id]]?.[0]??run.st[a.id]} c={ST[run.st[a.id]]?.[1]}/>}</div>
      <div className="t2 text-[13px]">{a.description}</div>{a.popularityNote&&<div className="t3 text-[12px]">{a.popularityNote}</div>}{a.note&&<div className="t3 mt-0.5 text-[12px]">{a.note}</div>}
      {a.kind==='download'&&<div className="mt-2 flex flex-wrap gap-2"><button className="btn btn-p" onClick={()=>api.tkOpenUrl(a.id).catch(e=>toast(errMsg(e),'err'))}><ExternalLink size={15}/>Download installer</button></div>}
      {a.kind==='companion'&&<div className="mt-2 flex flex-wrap gap-2"><button className="btn btn-p" onClick={()=>api.tkOpenStore(a.id).catch(e=>toast(errMsg(e),'err'))}><Store size={15}/>Install from Microsoft Store</button><button className="btn" onClick={()=>api.tkOpenUrl(a.id).catch(e=>toast(errMsg(e),'err'))}><Globe size={15}/>Open Web App</button></div>}
      {a.kind==='ai_provider'&&(()=>{const p=a.id==='groq-api'?'groq':'openrouter';return <div className="mt-2 flex flex-wrap items-center gap-2">{ai[p]?<><Pill t="Key saved" c="#059669"/><button className="btn" onClick={()=>saveKey(p,null)}>Remove</button></>:<><input type="password" autoComplete="off" className="input !w-[260px]" aria-label={`${a.name} API key`} placeholder="Paste API key" value={keys[p]} onChange={e=>setKeys(s=>({...s,[p]:e.target.value}))}/><button className="btn btn-p" disabled={!keys[p].trim()} onClick={()=>saveKey(p,keys[p])}><KeyRound size={15}/>Save</button></>}<button className="btn" onClick={()=>api.tkOpenUrl(a.id).catch(e=>toast(errMsg(e),'err'))}><ExternalLink size={15}/>Get a key</button></div>})()}
      {a.kind==='winget'&&det&&!det.wingetAvailable&&!has&&<button className="btn mt-2" onClick={()=>api.tkOpenUrl(a.id).catch(e=>toast(errMsg(e),'err'))}><ExternalLink size={15}/>Open official page</button>}
     </div></div>}

  const skip=onSkip&&<button className="btn" onClick={onSkip}>Skip</button>
  return <div>
   <div className="mb-3 flex flex-wrap items-center gap-2"><span className="t2 text-[13px]">Free open-source apps, installed only when you choose. Nothing is selected for you.</span><span className="flex-1"/>{skip}</div>
   {det&&!det.wingetAvailable&&<div className="glass mb-3 p-3 text-[13px]"><b>Batch install is not available.</b> Windows "App Installer" (winget) is missing or blocked on this PC. You can still open each app's official page below.</div>}
   <div className="mb-3 flex flex-wrap gap-2">{PRESETS.map(([n,ids])=><button key={n} className="chip" disabled={busy||!det?.wingetAvailable} onClick={()=>preset(ids)}>{n}</button>)}<button className="chip" disabled={busy} onClick={()=>{setSel(new Set());setOffice(det?.msOfficeDetected?'msoffice':null)}}>Clear selection</button></div>
   {cat.categories.map(k=>{const apps=cat.apps.filter(a=>a.category===k.id&&a.id!=='openrouter-api');return <section key={k.id} className="mb-2">
    <button className="mb-1.5 flex w-full items-center gap-1.5 border-0 bg-transparent p-0 text-left text-[15px] font-semibold" style={{color:'var(--tx)'}} aria-expanded={!!open[k.id]} onClick={()=>setOpen(o=>({...o,[k.id]:!o[k.id]}))}>{open[k.id]?<ChevronDown size={16}/>:<ChevronRight size={16}/>}{k.name}</button>
    {open[k.id]&&<>{k.id==='office'&&<label className="glass mb-2 flex items-center gap-3 p-3"><input type="radio" name="office" className="h-4 w-4 accent-blue-600" disabled={busy} checked={office==='msoffice'} onChange={()=>setOffice('msoffice')}/><b className="text-[14.5px]">Already have Microsoft Office / web Office</b>{det?.msOfficeDetected&&<Pill t="Detected" c="#059669"/>}</label>}{apps.map(row)}</>}</section>})}
   {run&&<div className="glass mt-3 p-3"><div className="mb-2 flex items-center gap-2"><b className="text-[14px]">{run.done?'Finished':'Installing'} {finished}/{run.ids.length}</b><span className="flex-1"/>{busy&&<button className="btn" onClick={()=>api.tkCancel().catch(e=>toast(errMsg(e),'err'))}><X size={15}/>Cancel</button>}{run.done&&<button className="btn" onClick={()=>setRun(null)}><CheckCircle2 size={15}/>Close</button>}</div>
    <div className="h-2 overflow-hidden rounded-full" style={{background:'var(--card3)'}}><div className="h-full bg-blue-600 transition-all" style={{width:`${run.ids.length?finished/run.ids.length*100:0}%`}}/></div>
    <details className="mt-2"><summary className="t2 cursor-pointer text-[13px]">Live output</summary><pre className="scroll mt-1 max-h-[180px] overflow-auto text-[11.5px] whitespace-pre-wrap">{run.log.join('\n')||'Waiting for output…'}</pre></details></div>}
   <div className="sticky bottom-0 mt-3 flex flex-wrap items-center gap-2 py-2" style={{background:'var(--solid)'}}>
    {confirm?<><span className="text-[13px]"><b>Install {queue.length} app{queue.length===1?'':'s'}.</b> Windows may ask for Administrator permission (UAC) for some apps.</span><span className="flex-1"/><button className="btn" onClick={()=>setConfirm(false)}>Back</button><button className="btn btn-p" onClick={start}>Start install</button></>
    :<>{skip}<span className="flex-1"/><button className="btn btn-p" disabled={busy||!queue.length||!det?.wingetAvailable} onClick={()=>setConfirm(true)}><Package size={15}/>Install selected ({queue.length})</button></>}</div>
  </div>
}

export function StarterToolkit(){
  const {set}=useApp();const close=()=>set('toolkitShown',true)
  return <div className="fixed inset-0 z-[64] grid place-items-center bg-black/60 backdrop-blur-sm fade"><div className="solid pop scroll max-h-[90vh] w-[min(820px,95vw)] overflow-auto p-6" role="dialog" aria-modal="true" aria-label="App Toolkit">
   <h2 className="m-0 mb-1 flex items-center gap-2 text-[22px]"><Package size={24} className="text-blue-400"/>Starter App Toolkit</h2><ToolkitView onSkip={close}/></div></div>
}

