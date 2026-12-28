import {Rich} from './ui'
import {useEffect,useState} from 'react'
import {ArrowUp,ArrowDown,KeyRound,Loader2,Copy,Sparkles,CheckCircle2,ClipboardPaste,Mail} from 'lucide-react'
import {useApp} from '../lib/store'
import {api,errMsg,type AiCfg,type AiReply,type QuickTask,type AiBriefing} from '../lib/api'
import {Switch,Drawer} from './ui'
import {makeDue} from '../lib/util'
import {OwnAi} from './OwnAi'

const NAME:Record<string,string>={groq:'Groq (cloud, free key, about 100 requests a day)',openrouter:'OpenRouter (backup, free models, about 50 requests a day)',ollama:'Ollama (on this PC, private)'}
const demo=!!import.meta.env.VITE_DEMO

export function AiSettings(){
  const {set,toast}=useApp()
  const [cfg,setCfg]=useState<AiCfg|null>(null),[key,setKey]=useState<Record<string,string>>({}),[models,setModels]=useState<Record<string,string[]>>({}),[busy,setBusy]=useState('')
  const load=()=>api.aiStatus().then(setCfg).catch(e=>toast(errMsg(e),'err'))
  useEffect(()=>{if(!demo)load()},[])
  if(demo)return <p className="t2 m-0">AI is available in the Windows app.</p>
  if(!cfg)return <Loader2 className="animate-spin" size={18}/>
  const put=(k:string,v:any)=>{set(k,v);setCfg(c=>c&&({...c,...(k==='aiEnabled'?{enabled:v}:k==='aiConsent'?{consent:v}:k==='aiOrder'?{order:v}:{})}))}
  const move=(i:number,d:number)=>{const o=[...cfg.order];const j=i+d;if(j<0||j>=o.length)return;[o[i],o[j]]=[o[j],o[i]];put('aiOrder',o)}
  const saveKey=async(p:'groq'|'openrouter',k:string|null)=>{try{await api.tkAiKeySet(p,k);setKey(s=>({...s,[p]:''}));await load();toast(k?'Key saved in Windows Credential Manager':'Key removed','ok')}catch(e){toast(errMsg(e),'err')}}
  const fetchModels=async(p:string)=>{setBusy('m'+p);try{setModels(m=>({...m,[p]:[]}));const l=await api.aiModels(p);setModels(m=>({...m,[p]:l}));if(!l.length)toast('No models found','err')}catch(e){toast(errMsg(e),'err')}setBusy('')}
  const test=async(p:string)=>{setBusy('t'+p);try{const r=await api.aiTest(p);toast(`${p} works (${r.model}, ${r.ms} ms)`,'ok')}catch(e){toast(errMsg(e),'err')}setBusy('')}
  const setModel=(p:string,m:string)=>{set(`aiModel_${p}`,m);setCfg(c=>c&&({...c,models:{...c.models,[p]:m}}))}
  return <div className="space-y-3">
    <div className="row !px-0"><div className="flex-1"><div>Use AI</div><div className="t3 text-[12px]">Off by default. Opening apps, files and folders never uses AI.</div></div><Switch on={cfg.enabled} label="Use AI" onChange={v=>put('aiEnabled',v)}/></div>
    {cfg.edition==='public'?<div className="rounded-lg p-3 text-[13px]" style={{background:'#10b98118',border:'1px solid #10b98155'}} aria-label="Local AI only">
      <b>This edition uses only AI on your PC.</b> Nothing is sent to any AI company. Install Ollama (Settings → App Toolkit) for AI here, or use <b>Ask my own AI</b> to copy text to ChatGPT, Gemini, Copilot or Claude under your own account.
      <TesterRequest public/>
    </div>:<TesterConsent cfg={cfg} put={put}/>}
    {cfg.order.map((p,i)=><div key={p} className="glass rounded-lg p-3">
      <div className="flex items-center gap-2"><b className="flex-1 text-[14px]">{cfg.order.length>1?`${i+1}. `:''}{NAME[p]}</b>
        {p!=='ollama'&&(cfg.keys as any)[p]&&<span className="text-[12px] text-emerald-600"><CheckCircle2 size={13} className="inline"/> Key saved</span>}
        {cfg.order.length>1&&<><button className="btn !py-1 text-[12.5px]" aria-label="Move up" disabled={i===0} onClick={()=>move(i,-1)}><ArrowUp size={14}/></button><button className="btn !py-1 text-[12.5px]" aria-label="Move down" disabled={i===cfg.order.length-1} onClick={()=>move(i,1)}><ArrowDown size={14}/></button></>}</div>
      {p!=='ollama'?<div className="mt-2 flex flex-wrap items-center gap-2"><KeyRound size={14}/><input className="input !w-auto flex-1" type="password" autoComplete="off" placeholder={(cfg.keys as any)[p]?'Replace key…':'Paste API key'} value={key[p]??''} onChange={e=>setKey(s=>({...s,[p]:e.target.value}))}/>
        <button className="btn btn-p !py-1 text-[12.5px]" disabled={!key[p]?.trim()} onClick={()=>saveKey(p as any,key[p])}>Save</button>{(cfg.keys as any)[p]&&<button className="btn !py-1 text-[12.5px]" onClick={()=>saveKey(p as any,null)}>Remove</button>}
        <button className="btn !py-1 text-[12.5px]" onClick={()=>api.tkOpenUrl(p+'-api').catch(()=>{})}>Get a free key</button></div>
      :<div className="t3 mt-1 text-[12px]">Install Ollama from Settings → App Toolkit, then download a model in Ollama. Nothing leaves this PC.</div>}
      {p==='openrouter'&&<div className="t2 mt-1 text-[12.5px]">Optional. Used only when Groq’s limit is reached or Groq is down, with your own key and only models that cost nothing. The free models are run by other companies. Many keep or train on what you send, so do not send private or work information. Web search still needs Groq.</div>}
      <div className="mt-2 flex flex-wrap items-center gap-2"><span className="t3 text-[12px]">Model</span>
        {models[p]?.length?<select className="input flex-1" value={cfg.models[p]} onChange={e=>setModel(p,e.target.value)}>{!models[p].includes(cfg.models[p])&&<option value={cfg.models[p]}>{cfg.models[p]||'First installed model'}</option>}{models[p].map(m=><option key={m}>{m}</option>)}</select>
        :<span className="flex-1 text-[13px]">{cfg.models[p]||'First installed model'}</span>}
        <button className="btn !py-1 text-[12.5px]" disabled={!!busy} onClick={()=>fetchModels(p)}>{busy==='m'+p?<Loader2 size={13} className="animate-spin"/>:null}Load models</button>
        <button className="btn !py-1 text-[12.5px]" disabled={!!busy} onClick={()=>test(p)}>{busy==='t'+p?<Loader2 size={13} className="animate-spin"/>:null}Test</button></div>
    </div>)}
  </div>
}

/** Closed test: written consent by e-mail to the owner before cloud AI can be allowed. */
function TesterConsent({cfg,put}:{cfg:AiCfg;put:(k:string,v:any)=>void}){
  const {settings}=useApp() as any
  const [mailed,setMailed]=useState(!!settings?.aiConsentAt)
  return <div className="rounded-lg p-3 text-[13px]" style={{background:'#f59e0b18',border:'1px solid #f59e0b55'}} aria-label="Tester consent">
    <b>Closed test: cloud AI needs your written consent.</b> With a cloud provider, only the text you send goes from this PC to that provider, under its own terms (free tiers may log or train on prompts). The Streamic never receives your prompts. Built-in commands never use AI.
    {cfg.consent&&settings?.aiConsentName?<div className="mt-2 text-emerald-700 dark:text-emerald-400">Consent given by {settings.aiConsentName} on {String(settings.aiConsentAt??'').slice(0,10)} (version {settings.aiConsentVersion}). <button className="btn !py-1 text-[12.5px] ml-1" onClick={()=>{put('aiConsent',false);put('aiEnabled',false);put('aiConsentName',null);put('aiConsentAt',null);put('aiConsentVersion',null);setMailed(false)}}>Withdraw consent</button></div>
    :<TesterRequest onMailed={()=>setMailed(true)}>
      <label className="mt-2 flex items-center gap-2"><input type="checkbox" disabled={!mailed} checked={cfg.consent} onChange={async e=>{if(!e.target.checked){put('aiConsent',false);return}const v=await api.editionInfo().catch(()=>({consentVersion:'?'}) as any);put('aiConsentVersion',v.consentVersion);put('aiConsentAt',new Date().toISOString());put('aiConsent',true)}}/>I have sent the consent e-mail and I agree to its terms.</label>
    </TesterRequest>}
  </div>
}
function TesterRequest({public:pub,onMailed,children}:{public?:boolean;onMailed?:()=>void;children?:any}){
  const {set,toast}=useApp()
  const [name,setName]=useState('')
  const mail=async()=>{try{await api.testerConsentEmail(name);if(!pub)set('aiConsentName',name.trim());onMailed?.();toast('Your mail app opened. Check the text and press Send yourself.','ok')}catch(e){toast(errMsg(e),'err')}}
  return <div className="mt-2">
    <div className="t2 text-[12.5px]">{pub?'Want to join the closed test with cloud AI? E-mail your written consent to The Streamic.':'Step 1: type your full name and open the consent e-mail. Step 2: press Send in your mail app. Step 3: tick the box.'}</div>
    <div className="mt-1.5 flex flex-wrap items-center gap-2"><input className="input !w-auto flex-1" aria-label="Your full name" placeholder="Your full name" value={name} onChange={e=>setName(e.target.value)}/><button className="btn !py-1 text-[12.5px]" disabled={name.trim().length<2} onClick={mail}><Mail size={14}/>{pub?'Request tester access':'Open consent e-mail'}</button></div>
    {children}
  </div>
}

const TASKS:[string,string][]=[['summarise','Summarise'],['explain','Explain'],['rewrite','Rewrite'],['proofread','Proofread'],['translate','Translate'],['extract','Key points & actions'],['draft','Draft email/message'],['ask','Ask a question']]

export interface AiToolsInit{task?:string;text?:string;clipboard?:boolean}
export function AiTools({onClose,init}:{onClose:()=>void;init?:AiToolsInit}){
  const {toast,reload,goSettings}=useApp()
  const [tab,setTab]=useState<'write'|'quick'|'brief'>('write')
  const [text,setText]=useState(init?.text??''),[lang,setLang]=useState('French'),[hint,setHint]=useState(init?.task??''),[out,setOut]=useState<AiReply|null>(null),[busy,setBusy]=useState(''),[err,setErr]=useState('')
  const [qt,setQt]=useState(''),[q,setQ]=useState<QuickTask|null>(null),[br,setBr]=useState<AiBriefing|null>(null)
  const go=async(fn:()=>Promise<void>,b:string)=>{setBusy(b);setErr('');try{await fn()}catch(e){setErr(errMsg(e))}setBusy('')}
  const runTask=(t:string)=>go(async()=>{setOut(null);setOut(await api.aiRun(t,text,t==='translate'?lang:undefined))},t)
  const addTask=()=>go(async()=>{if(!q)return;const m=makeDue(q.date??'',q.time??null);await api.save('task',{title:q.title,notes:q.notes||undefined,priority:q.priority,due:m.due,hasTime:m.hasTime,done:false});setQ(null);setQt('');reload();toast('Task added','ok')},'add')
  useEffect(()=>{if(tab==='brief'&&!br&&!demo)go(async()=>setBr(await api.aiBriefing(false)),'b0')},[tab])
  const paste=()=>go(async()=>{setText(await api.clipText());setOut(null)},'paste')
  useEffect(()=>{if(init?.clipboard)paste()},[])
  const draft=()=>go(async()=>{if(!out)return;const cut=await api.emailDraft(out.text);toast(cut?'Draft opened (shortened). The full text is on the clipboard: press Ctrl+V.':'Draft opened in your mail app. Nothing was sent.','ok')},'mail')
  const Spin=({k}:{k:string})=>busy===k?<Loader2 size={14} className="animate-spin"/>:null
  return <Drawer title="AI tools (Beta)" onClose={onClose}>
    {demo?<p className="t2">AI tools are available in the Windows app.</p>:<>
    <div className="mb-3 flex gap-2">{([['write','Write & read'],['quick','Quick Add'],['brief',"Today's briefing"]] as const).map(([k,l])=><button key={k} className={'chip'+(tab===k?' on':'')} onClick={()=>{setTab(k);setErr('')}}>{l}</button>)}</div>
    {tab==='write'&&<>
      <div className="mb-1.5 flex items-center gap-2"><button className="btn !py-1 text-[12.5px]" disabled={!!busy} onClick={paste}><Spin k="paste"/><ClipboardPaste size={14}/>Paste from clipboard</button><span className="t3 text-[11.5px]">Nothing is sent until you press a button below.</span></div>
      <textarea className="input w-full" rows={8} placeholder="Paste text, or describe the email to draft, or ask a question…" value={text} onChange={e=>setText(e.target.value)}/>
      <div className="my-2 flex flex-wrap gap-1.5">{TASKS.map(([k,l])=><button key={k} className={'btn !py-1 text-[12.5px]'+(hint===k?' btn-p':'')} disabled={!!busy||!text.trim()} onClick={()=>{setHint('');runTask(k)}}><Spin k={k}/>{l}</button>)}</div>
      <div className="mb-2"><OwnAi text={text}/></div>
      <label className="t3 flex items-center gap-2 text-[12px]">Translate to<input className="input !w-40" value={lang} onChange={e=>setLang(e.target.value)}/></label>
      {out&&<div className="glass mt-3 rounded-lg p-3"><div className="whitespace-pre-wrap text-[13.5px]"><Rich t={out.text}/></div>
        <div className="t3 mt-2 flex items-center gap-2 text-[11.5px]"><span className="flex-1">{out.provider} · {out.model} · {out.cached?'saved answer, 0 requests used':`${(out.ms/1000).toFixed(1)} s`}{out.truncated?' · long text was shortened':''}</span>
        <button className="btn !py-1 text-[12.5px]" onClick={()=>navigator.clipboard.writeText(out.text).then(()=>toast('Copied','ok'))}><Copy size={13}/>Copy</button>
        <button className="btn !py-1 text-[12.5px]" disabled={!!busy} title="Opens a new draft in your mail app. You choose who it goes to. Nothing is sent." onClick={draft}><Spin k="mail"/><Mail size={13}/>Open as email draft</button></div></div>}
    </>}
    {tab==='quick'&&<>
      <p className="t2 mt-0 text-[13px]">Type it like you'd say it, e.g. "dentist next Tuesday 3pm, important". You check it before it's added.</p>
      <div className="flex gap-2"><input className="input flex-1" value={qt} onChange={e=>setQt(e.target.value)} onKeyDown={e=>{if(e.key==='Enter'&&qt.trim())go(async()=>setQ(await api.aiQuickAdd(qt)),'q')}}/><button className="btn btn-p" disabled={!!busy||!qt.trim()} onClick={()=>go(async()=>setQ(await api.aiQuickAdd(qt)),'q')}><Spin k="q"/><Sparkles size={14}/>Read it</button></div>
      {q&&<div className="glass mt-3 space-y-2 rounded-lg p-3 text-[13.5px]">
        <input className="input w-full" value={q.title} onChange={e=>setQ({...q,title:e.target.value})}/>
        <div className="flex gap-2"><input className="input !w-auto" type="date" value={q.date??''} onChange={e=>setQ({...q,date:e.target.value||null})}/><input className="input !w-auto" type="time" value={q.time??''} disabled={!q.date} onChange={e=>setQ({...q,time:e.target.value||null})}/>
          <select className="input !w-auto" value={q.priority} onChange={e=>setQ({...q,priority:e.target.value as any})}><option value="H">High</option><option value="M">Medium</option><option value="L">Low</option></select></div>
        {q.notes&&<div className="t3 text-[12px]">{q.notes}</div>}
        <div className="flex justify-end gap-2"><button className="btn" onClick={()=>setQ(null)}>Cancel</button><button className="btn btn-p" disabled={!q.title.trim()||!!busy} onClick={addTask}>Add task</button></div></div>}
    </>}
    {tab==='brief'&&<>
      {br?<div className="space-y-3 text-[13.5px]">
        {br.weather?<div aria-label="Weather today">{br.weather}</div>:<div className="t3 text-[12px]">Add your city in Settings to see the weather here.</div>}
        <div><b>Overdue ({br.overdue.length})</b>{br.overdue.length?<ul className="my-1 pl-5">{br.overdue.map((t,i)=><li key={i}>{t}</li>)}</ul>:<div className="t3">Nothing overdue.</div>}</div>
        <div><b>Due today ({br.today.length})</b>{br.today.length?<ul className="my-1 pl-5">{br.today.map((t,i)=><li key={i}>{t}</li>)}</ul>:<div className="t3">Nothing due today.</div>}</div>
        {br.summary&&<div className="glass rounded-lg p-3 whitespace-pre-wrap">{br.summary.text}<div className="t3 mt-1 text-[11.5px]">{br.summary.provider} · {br.summary.model}</div></div>}
        {br.aiError&&<div className="text-[12.5px] text-red-600">{br.aiError}</div>}
        <button className="btn" disabled={!!busy||(!br.overdue.length&&!br.today.length)} onClick={()=>go(async()=>setBr(await api.aiBriefing(true)),'b1')}><Spin k="b1"/><Sparkles size={14}/>Write my briefing with AI</button>
        <div className="t3 text-[12px]">Only task titles and times are sent, and only when you press this.</div>
      </div>:<Loader2 size={18} className="animate-spin"/>}
    </>}
    {err&&<div className="mt-3 rounded-lg p-2 text-[12.5px] text-red-600" style={{background:'#dc262612'}}>{err} {/Settings → AI/.test(err)&&<button className="btn !py-1 text-[12.5px] ml-1" onClick={()=>{onClose();goSettings('ai')}}>Open Settings → AI</button>}</div>}
    </>}
  </Drawer>
}
