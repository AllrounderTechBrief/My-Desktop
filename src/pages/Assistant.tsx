import {Rich} from '../components/ui'
import {useEffect,useRef,useState} from 'react'
import {lookNow} from '../components/ScreenLook'
import {ScanEye,Trash2,Sparkles,Mic,Send,Volume2,VolumeX,Radio,Settings as Gear,Loader2,Undo2,ExternalLink,ArrowRight,Mail,CheckSquare,CalendarDays,Timer,Sun,Pause,Play,Square,Paperclip,Copy} from 'lucide-react'
import {useApp,type Page} from '../lib/store'
import {localAnswer} from '../lib/organiser'
import {openOrganiser} from './Organiser'
import {takeQuickAsk} from '../lib/quickask'
import {api,listen,errMsg,type VoiceAction,type WakeStatus,type AiTurn,type AgentUsage} from '../lib/api'
import {focus} from '../lib/hooks'
import {cn} from '../lib/util'
import {AiTools,type AiToolsInit} from '../components/Ai'
import {matchRoutine,runRoutine,type Routine} from '../lib/routines'
import {open as pickFiles} from '@tauri-apps/plugin-dialog'
import type {Attached} from '../lib/api'

export interface ChatMsg{
  id:string
  role:'user'|'assistant'
  text:string
  action?:VoiceAction
  undo?:any
  join?:{url:string;title:string}
  tab?:string
}

const SUGGESTIONS=[
  {label:'Open Gmail',q:'Open Gmail',icon:Mail},
  {label:"What's on my day?",q:"What's on my day?",icon:Sun},
  {label:'Join next meeting',q:'Join next meeting',icon:CalendarDays},
  {label:'Morning briefing',q:'Morning briefing',icon:Sun},
  {label:'Overdue tasks',q:'Show overdue tasks',icon:CheckSquare},
  {label:'Latest tech news (web)',q:'What are the top tech news stories today?',icon:Sparkles},
  {label:'Open Calendar',q:'Show my calendar',icon:CalendarDays},
  {label:'Start 25m Focus',q:'Start focus timer',icon:Timer},
]

export function AssistantPage(){
  const {settings,set,go,goSettings,setEditTask,reload,run,toast,tasks,dates,notes,accounts}=useApp()
  const [msgs,setMsgs]=useState<ChatMsg[]>(()=>{
    try{const s=localStorage.getItem('mdh_chat')??sessionStorage.getItem('mdh_chat');return s?JSON.parse(s):[]}catch{return[]}
  })
  const [input,setInput]=useState(''),[tools,setTools]=useState<false|AiToolsInit>(false)
  const [busy,setBusy]=useState(false)
  const [listening,setListening]=useState(false)
  const [level,setLevel]=useState(0)
  const [usage,setUsage]=useState<AgentUsage|null>(null)
  const [wake,setWake]=useState<WakeStatus|null>(null)
  const listRef=useRef<HTMLDivElement>(null)
  const msgsRef=useRef(msgs)
  msgsRef.current=msgs

  useEffect(()=>{
    try{localStorage.setItem('mdh_chat',JSON.stringify(msgs.slice(-50).map(({undo,...m})=>m)))}catch{}
    listRef.current?.scrollTo({top:listRef.current.scrollHeight,behavior:'smooth'})
  },[msgs])

  const loadMeta=()=>{
    api.agentUsage().then(setUsage).catch(()=>{})
    api.voiceWakeStatus().then(setWake).catch(()=>{})
  }
  useEffect(()=>{loadMeta()},[])

  const voiceOn=settings.voiceEnabled!==false
  const [tts,setTts]=useState<'idle'|'on'|'paused'>('idle')
  const [files,setFiles]=useState<Attached[]>([]),[askC,setAskC]=useState('')
  const [aicfg,setAicfg]=useState<Awaited<ReturnType<typeof api.aiStatus>>|null>(null)
  useEffect(()=>{api.aiStatus().then(setAicfg).catch(()=>{})},[])
  const prov=aicfg?.order.find(p=>p==='ollama'||aicfg.keys[p as 'groq'|'openrouter'])
  const PN:Record<string,string>={groq:'Groq',openrouter:'OpenRouter',ollama:'Ollama (this PC)'}
  const backup=prov==='groq'&&!!aicfg?.keys.openrouter,notice=backup?2:1
  const cc=settings.cloudConsent as {on?:boolean;provider?:string;model?:string;notice?:number}|undefined
  const consent=prov==='ollama'||!!(prov&&cc?.on&&cc.provider===prov&&cc.model===(aicfg?.models[prov]||'auto')&&cc.notice===notice)
  const addFiles=async()=>{const sel=await pickFiles({multiple:true,filters:[{name:'Documents and images',extensions:['pdf','docx','xlsx','pptx','txt','md','csv','png','jpg','jpeg','webp']}]});const ps=Array.isArray(sel)?sel:sel?[sel]:[];for(const p of ps){try{const f=await api.attachRead(p);setFiles(x=>[...x.filter(y=>y.path!==f.path),f])}catch(e){toast(errMsg(e),'err')}}}
  const askFiles=async(q:string,ok=false)=>{
    if(!aicfg?.enabled||!prov){toast('AI is not set up. Open Settings → AI to connect.','err');return}
    if(!consent&&!ok){setAskC(q);return}
    setInput('');const fs=files;setFiles([]);setAskC('')
    setMsgs(m=>[...m,{id:String(Date.now())+'u',role:'user',text:(q||'Analyse the attached file(s).')+'\n📎 '+fs.map(f=>f.name).join(', ')}]);setBusy(true)
    try{const r=await api.aiRun('ask',`${q||'Analyse these and summarise the key points.'}\n\n`+fs.map(f=>`[${f.name}]\n${f.text}`).join('\n\n'));setMsgs(m=>[...m,{id:String(Date.now())+'a',role:'assistant',text:`${r.text}\n\n— AI (Beta) · ${PN[r.provider]||r.provider} · ${r.model}`}])}
    catch(e){setMsgs(m=>[...m,{id:String(Date.now())+'e',role:'assistant',text:errMsg(e)}])}
    setBusy(false)}
  const syn=typeof window!=='undefined'?window.speechSynthesis:undefined
  const stopTts=()=>{syn?.cancel();setTts('idle')}
  const speak=(t:string)=>{
    if(!voiceOn||settings.voiceSpeak===false||!t)return
    if(!syn){api.voiceSpeak(t).catch(()=>{});return}
    syn.cancel();const u=new SpeechSynthesisUtterance(t)
    u.onend=u.onerror=()=>setTts('idle');setTts('on');syn.speak(u)
  }
  const setVoice=async(on:boolean)=>{
    set('voiceEnabled',on)
    if(on)return
    stopTts()
    if(listening){await api.voiceCancel().catch(()=>{});setListening(false)}
    if(wake?.listening){const r=await api.voiceWakeSetEnabled(false).catch(()=>null);if(r)setWake(r);set('voiceAlwaysListen',false)}
  }

  const runAction=async(a:VoiceAction)=>{
    let undo:any=null
    if(a.kind==='open_mail')go('mail')
    else if(a.kind==='open_home')go('home')
    else if(a.kind==='open_files')go('files')
    else if(a.kind==='open_wallpapers')go('wallpapers')
    else if(a.kind==='open_focus')go('focus')
    else if(a.kind==='open_settings')go('settings')
    else if(a.kind==='open_notes')go('notes')
    else if(a.kind==='list_tasks'||a.kind==='show_overdue')go('tasks')
    else if(a.kind==='show_calendar'||a.kind==='find_event')go('calendar')
    else if(a.kind==='open_task'){go('tasks');if(a.payload?.id)setEditTask(a.payload.id)}
    else if(a.kind==='start_focus'){focus.start();go('focus')}
    else if(a.kind==='open_desktop'&&a.payload?.target){await api.voiceExecuteAction(a.kind,a.payload)}
    else if(a.kind==='open_target'&&a.payload?.target){await run(api.open(a.payload.target))}
    else if(a.kind==='routine'&&a.payload?.name){const rt=((settings.routines as Routine[])||[]).find(r=>r.name===a.payload.name);if(rt)runRoutine(rt,{go,toast})}
    else if(a.kind==='navigate'&&a.payload?.page){if(a.payload.app)try{sessionStorage.setItem('mdh_creator_app',a.payload.app)}catch{};go(a.payload.page as Page)}
    else if(a.kind==='open_ai_tools'){setTools({task:a.payload?.task,text:a.payload?.text,clipboard:!!a.payload?.clipboard})}
    else if(a.kind==='ai_turn'){
      const t=a.payload as AiTurn
      if(t?.openTargets?.length){for(const tg of t.openTargets)await run(api.open(tg))}
      if(t?.startFocusMins){focus.start();go('focus')}
      else if(t?.navigatePage)go(t.navigatePage as Page)
      if(t?.steps?.some(s=>s.op==='create_task'||s.op==='complete_task'))reload('task')
      if(t?.steps?.some(s=>s.op==='create_note'))reload('note')
      const firstUndo=t?.steps?.find(s=>s.undo)?.undo
      if(firstUndo)undo=firstUndo
    }
    if(!a.confirm&&a.kind!=='choose')speak(a.spoken)
    return undo
  }

  const sendText=async(rawText:string)=>{
    const text=rawText.trim()
    if(files.length&&!busy)return askFiles(text)
    if(!text||busy)return
    setInput('')
    const userMsg:ChatMsg={id:String(Date.now())+'u',role:'user',text}
    setMsgs(m=>[...m,userMsg])
    const rt=matchRoutine(text,(settings.routines as Routine[])||[])
    if(rt){setMsgs(m=>[...m,{id:String(Date.now())+'a',role:'assistant',text:`Running "${rt.name}": ${rt.steps.map(s=>s.label).join(' → ')}`}]);runRoutine(rt,{go,toast});return}
    setBusy(true)
    try{
      const l=await localAnswer(text,{tasks,dates,notes,accounts,settings})
      if(l){setMsgs(m=>[...m,{id:String(Date.now())+'a',role:'assistant',text:l.text,tab:l.tab,join:l.join?{url:l.join.joinUrl!,title:l.join.title}:undefined}]);if(l.changed)reload(l.changed);setBusy(false);return}
      const hist=msgsRef.current.slice(-6).map(m=>({role:m.role,content:m.text}))
      const a=await api.voiceResolveText(text,hist)
      const undo=await runAction(a)
      setMsgs(m=>[...m,{id:String(Date.now())+'a',role:'assistant',text:a.message,action:a,undo}])
    }catch(e){
      const msg=errMsg(e)
      setMsgs(m=>[...m,{id:String(Date.now())+'e',role:'assistant',text:msg}])
    }
    setBusy(false)
    api.agentUsage().then(setUsage).catch(()=>{})
  }
  const sendRef=useRef(sendText);sendRef.current=sendText
  useEffect(()=>{const h=()=>{const t=takeQuickAsk();if(t)sendRef.current(t)};h();window.addEventListener('quick-ask',h);return()=>window.removeEventListener('quick-ask',h)},[])

  const finishVadCapture=async()=>{
    setListening(false);setLevel(0);setBusy(true)
    try{
      const hist=msgsRef.current.slice(-6).map(m=>({role:m.role,content:m.text}))
      const res=await api.voiceStopAndResolve(false,hist)
      if(!res.cancelled&&res.transcript){
        const userMsg:ChatMsg={id:String(Date.now())+'u',role:'user',text:res.transcript}
        if(res.action){
          const undo=await runAction(res.action)
          setMsgs(m=>[...m,userMsg,{id:String(Date.now())+'a',role:'assistant',text:res.action!.message,action:res.action,undo}])
        }else{
          setMsgs(m=>[...m,userMsg])
        }
      }
    }catch(e){toast(errMsg(e),'err')}
    setBusy(false)
  }
  const finishVadRef=useRef(finishVadCapture)
  finishVadRef.current=finishVadCapture

  useEffect(()=>{
    const o1=listen('voice-level',e=>{if(typeof e?.level==='number')setLevel(e.level)})
    const o2=listen('voice-vad-ready',()=>{finishVadRef.current()})
    const o3=listen('voice-wake-result',e=>{
      if(e?.transcript&&e?.action){
        setMsgs(m=>[...m,{id:String(Date.now())+'wu',role:'user',text:e.transcript},{id:String(Date.now())+'wa',role:'assistant',text:e.action.message,action:e.action}])
      }
    })
    return()=>{o1();o2();o3()}
  },[])

  const toggleMic=async()=>{
    if(listening){
      await finishVadCapture()
      return
    }
    try{
      await api.voiceStartVad()
      setListening(true)
    }catch(e){toast(errMsg(e),'err')}
  }

  const confirmMsgAction=async(msgId:string,a:VoiceAction)=>{
    try{
      const r=await api.voiceExecuteConfirmed(a.kind,a.payload)
      speak(r.spoken)
      if(a.kind==='create_note')reload('note')
      else reload('task')
      setMsgs(m=>m.map(x=>x.id===msgId?{...x,text:r.message,undo:r.undo,action:{...a,confirm:false,message:r.message}}:x))
    }catch(e){toast(errMsg(e),'err')}
  }

  const doUndo=async(msgId:string,undo:any)=>{
    try{
      const res=await api.voiceUndo(undo)
      toast(res,'ok');reload('task');reload('note')
      setMsgs(m=>m.map(x=>x.id===msgId?{...x,undo:null,text:x.text+' (Undone)'}:x))
    }catch(e){toast(errMsg(e),'err')}
  }

  const toggleAlways=async()=>{
    const next=!wake?.enabled
    const r=await run(api.voiceWakeSetEnabled(next),next?'Always listening started ("Hey Hub")':'Always listening stopped')
    if(r){setWake(r);set('voiceAlwaysListen',next)}
  }

  const speaking=settings.voiceSpeak!==false

  return <div className="flex min-h-0 flex-1 flex-col gap-3 px-6 pb-4 max-[1100px]:px-4">
    <div className="glass flex flex-none flex-wrap items-center gap-2.5 px-4 py-2.5 text-[13px]">
      <Sparkles size={18} className="text-indigo-400"/>
      <span className="font-semibold">Desktop Assistant</span>
      <button className={cn('chip cursor-pointer',wake?.listening?'!border-emerald-500/60 !bg-emerald-500/20 text-emerald-300':'')} onClick={toggleAlways}>
        <Radio size={13} className={wake?.listening?'animate-pulse text-emerald-400':''}/>
        {wake?.listening?`Listening for "${wake.wakePhrase}"`:'Always listen: Off'}
      </button>
      <button className={cn('chip cursor-pointer',usage?.ready?'text-indigo-300':'t3')} title="Built-in commands never use Groq. Click for AI setup." onClick={()=>goSettings('ai')}>
        {usage?.ready?`AI Beta · Groq · ${usage.remaining!=null&&usage.limit!=null?`${usage.remaining}/${usage.limit} left today`:`${usage.today} used today`}${usage.resetAt?` · resets ${new Date(usage.resetAt*1000).toLocaleTimeString([],{hour:'2-digit',minute:'2-digit'})}`:''}`:'AI (Beta): not set up'}
      </button>
      <div className="ml-auto flex items-center gap-1.5">
        <button className={cn('chip cursor-pointer',voiceOn&&'on')} onClick={()=>setVoice(!voiceOn)} title="Voice is in Beta">Voice (Beta): {voiceOn?'On':'Off'}</button>
        {voiceOn&&<button className="ib" aria-label={speaking?'Mute voice output':'Unmute voice output'} title={speaking?'Mute voice output':'Unmute voice output'} onClick={()=>{if(speaking)stopTts();set('voiceSpeak',!speaking)}}>{speaking?<Volume2 size={16}/>:<VolumeX size={16}/>}</button>}
        {tts!=='idle'&&<>
          {tts==='on'?<button className="ib" aria-label="Pause speaking" title="Pause speaking" onClick={()=>{syn?.pause();setTts('paused')}}><Pause size={15}/></button>
          :<button className="ib" aria-label="Resume speaking" title="Resume speaking" onClick={()=>{syn?.resume();setTts('on')}}><Play size={15}/></button>}
          <button className="ib" aria-label="Stop speaking" title="Stop speaking" onClick={stopTts}><Square size={14}/></button>
        </>}
        {msgs.length>0&&<button className="ib" aria-label="Clear chat history" title="Clear chat history" onClick={()=>{if(window.confirm('Clear the chat history?'))setMsgs([])}}><Trash2 size={15}/></button>}
        <button className="btn !py-1 text-[12.5px]" title="Or press Ctrl+Alt+L in any window" onClick={()=>lookNow(toast)}><ScanEye size={14}/>Look at my screen</button>
        <button className="btn !py-1 text-[12.5px]" onClick={()=>setTools({})}><Sparkles size={14}/>AI tools (Beta)</button>
        <button className="btn !py-1 text-[12.5px]" onClick={()=>goSettings('ai')}><Gear size={14}/>AI setup</button>
      </div>
    </div>

    <div ref={listRef} className="glass scroll flex min-h-0 flex-1 flex-col gap-3 p-4">
      {msgs.length===0&&<div className="m-auto max-w-[560px] text-center">
        <div className="mx-auto mb-3 grid h-12 w-12 place-items-center rounded-2xl bg-gradient-to-br from-indigo-500 to-blue-600 text-white shadow-lg"><Sparkles size={24}/></div>
        <h2 className="m-0 text-[20px] font-semibold">How can I help on your desktop?</h2>
        <p className="t2 mt-1 mb-4 text-[13.5px]">Type below, click the mic and speak naturally, or say <b>“Hey Hub, open Gmail”</b> hands-free when Always Listen is on.</p>
        <div className="grid gap-2 sm:grid-cols-2">
          {SUGGESTIONS.map(s=><button key={s.q} className="row border text-left" style={{borderColor:'var(--bd)',background:'var(--card2)'}} onClick={()=>sendText(s.q)}>
            <s.icon size={15} className="flex-none text-blue-400"/>
            <span className="flex-1 truncate text-[13px] font-medium">{s.label}</span>
            <ArrowRight size={13} className="t3"/>
          </button>)}
        </div>
      </div>}

      {msgs.map(m=><div key={m.id} className={cn('flex flex-col gap-1.5',m.role==='user'?'items-end':'items-start')}>
        <div className={cn('max-w-[82%] whitespace-pre-wrap rounded-2xl px-4 py-2.5 text-[14px] leading-relaxed',m.role==='user'?'bg-blue-600 text-white':'')} style={m.role==='assistant'?{background:'var(--card2)',border:'1px solid var(--bd)'}:undefined}>
          {m.role==='assistant'?<Rich t={m.text}/>:m.text}
        </div>
        {(m.join||m.tab)&&<div className="flex gap-1.5">{m.join&&<button className="chip" onClick={()=>run(api.joinOpen(m.join!.url))}>Join now</button>}{m.tab&&<button className="chip" onClick={()=>openOrganiser(m.tab!,go)}>Open in Organiser<ArrowRight size={12}/></button>}</div>}
        {m.role==='assistant'&&m.action?.kind==='ai_turn'&&m.text.length>80&&<button className="chip" onClick={async()=>{const q=msgs[msgs.indexOf(m)-1]?.text??'Assistant answer';if(await run(api.save('note',{title:`Research: ${q.slice(0,70)}`,body:m.text+'\n\n(Written by AI. Check important facts.)',tags:['research'],pinned:false,color:'blue'}),'Saved to Notes'))reload('note')}}>Save to Notes</button>}
        {m.action?.kind==='ai_turn'&&(m.action.payload as AiTurn)?.steps?.length>0&&<div className="flex flex-wrap gap-1.5">
          {(m.action.payload as AiTurn).steps.map((st,i)=><button key={i} className="chip hover:bg-[var(--card3)]" onClick={()=>{if(st.page)go(st.page as Page);else if(st.target)run(api.open(st.target))}}>
            <span>✓ {st.label}</span>
            {st.page&&<ArrowRight size={12}/>}
          </button>)}
        </div>}
        {m.action?.candidates&&m.action.candidates.length>0&&<div className="flex w-full max-w-[82%] flex-col gap-1">
          {m.action.candidates.map((c,i)=><button key={c.id+i} className="row border text-left text-[13px]" style={{borderColor:'var(--bd)',background:'var(--card2)'}} onClick={()=>{
            if(c.kind==='mail'){const [aid,tid]=c.id.split(':');if(aid&&tid)run(api.mailOpen(aid,tid))}
            else if(c.kind==='task'){go('tasks');setEditTask(c.id)}
            else if(c.kind==='shortcut'&&c.target&&window.confirm(`Create a desktop shortcut to ${c.title}?`)){run(api.voiceExecuteConfirmed('create_shortcut',{target:c.target,label:c.title}))}
            else if(c.target?.startsWith('startapp:')){run(api.voiceExecuteAction('open_desktop',{target:c.target,label:c.title}))}
            else if(c.target){run(api.open(c.target))}
          }}>
            <span className="min-w-0 flex-1"><div className="truncate font-medium">{c.title}</div>{c.subtitle&&<div className="t3 truncate text-[12px]">{c.subtitle}</div>}</span>
            <ExternalLink size={13} className="t3"/>
          </button>)}
        </div>}
        {m.action?.confirm&&<div className="flex gap-2">
          <button className="btn btn-p !py-1 text-[12.5px]" onClick={()=>confirmMsgAction(m.id,m.action!)}>Confirm</button>
        </div>}
        {m.undo&&<button className="btn !py-1 text-[12px]" onClick={()=>doUndo(m.id,m.undo)}><Undo2 size={13}/>Undo</button>}
        {m.action?.kind==='ai_turn'&&<button className="chip cursor-pointer" title="Copy answer" onClick={()=>navigator.clipboard.writeText(m.text.replace(/\n\n— AI \(Beta\).*$/s,'')).then(()=>toast('Copied','ok'))}><Copy size={12}/>Copy</button>}
      </div>)}

      {busy&&<div className="flex items-center gap-2 text-[13px] t2"><Loader2 size={15} className="animate-spin"/>Thinking & running…</div>}
    </div>

    {askC!==''||files.length?<div className="glass flex flex-none flex-wrap items-center gap-1.5 p-2 text-[12.5px]">
      {files.map(f=><span key={f.path} className="chip on">📎 {f.name}<button className="ml-1" aria-label="Remove" onClick={()=>setFiles(x=>x.filter(y=>y!==f))}>×</button></span>)}
      {prov&&<span className="t3">→ {consent?'Cloud AI enabled · ':''}{PN[prov]}{aicfg?.models[prov]?` (${aicfg.models[prov]})`:''}</span>}
      {askC!==''&&!consent&&prov&&<div className="w-full rounded-lg border border-yellow-500/40 bg-yellow-500/10 p-2.5"><b>Enable Cloud AI in WorkDesk?</b> WorkDesk sends only your question and the attached files' text (OCR runs on this PC) to {PN[prov]}.{prov==='openrouter'?' OpenRouter may forward it to another model provider whose retention and training practices can differ.':''}{backup?' If Groq’s limit is reached, the same text goes to OpenRouter instead, because you saved an OpenRouter key. Its free models may keep or train on it.':''} Nothing else on your PC is uploaded. You can turn this off in Settings → AI.
        <div className="mt-2 flex gap-2"><button className="btn btn-p !py-1 text-[12.5px]" onClick={()=>{set('cloudConsent',{on:true,provider:prov,model:aicfg?.models[prov]||'auto',scope:'question + attached file text',notice,at:new Date().toISOString()});askFiles(askC,true)}}>Enable Cloud AI</button><button className="btn !py-1 text-[12.5px]" onClick={()=>setAskC('')}>Keep AI local only</button></div></div>}
    </div>:null}
    <form className="glass flex flex-none items-center gap-2 p-2.5" onSubmit={e=>{e.preventDefault();sendText(input)}}>
      <button type="button" className="ib h-10 w-10 flex-none" aria-label="Attach files" title="Attach files (images are read on this PC)" onClick={addFiles}><Paperclip size={18}/></button>
      {voiceOn&&<button type="button" className={cn('grid h-10 w-10 flex-none place-items-center rounded-xl border-0 text-white transition',listening?'bg-red-500 animate-pulse':'bg-blue-600 hover:bg-blue-500')} aria-label={listening?'Stop listening':'Click to speak'} title={listening?'Listening… click to stop (or just pause)':'Click to speak (auto-stops when you finish)'} onClick={toggleMic}>
        <Mic size={18}/>
      </button>}
      {listening?<div className="flex flex-1 items-center gap-3 px-2">
        <span className="text-[13px] font-medium text-red-400">Listening… speak naturally</span>
        <div className="h-2 flex-1 overflow-hidden rounded-full bg-black/20"><div className="h-full bg-red-500 transition-[width] duration-75" style={{width:`${Math.max(8,Math.round(level*100))}%`}}/></div>
      </div>:
      <input className="w-full border-0 bg-transparent px-2 text-[14px] outline-none" placeholder='Ask anything or give a command (e.g. "Open Gmail", "What is on my day?")…' value={input} onChange={e=>setInput(e.target.value)}/>}
      <button className="btn btn-p" type="submit" disabled={busy||!input.trim()}><Send size={15}/>Send</button>
    </form>
    {tools&&<AiTools init={tools} onClose={()=>setTools(false)}/>}
  </div>
}
