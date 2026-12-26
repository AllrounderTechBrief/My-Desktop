import {useCallback,useEffect,useRef,useState} from 'react'
import {Mic,MicOff,X,Volume2,VolumeX,Check,AlertTriangle,Undo2,Download,Settings as Gear,Loader2,Sparkles} from 'lucide-react'
import {useApp,type Page} from '../lib/store'
import {api,listen,errMsg,type VoiceAction,type VoiceCheckPrompt,type VoiceCheckResult,type VoiceModel,type MicStatus,type AiTurn} from '../lib/api'
import {focus} from '../lib/hooks'
import {Modal} from './ui'
import {cn} from '../lib/util'

type Stage='idle'|'listening'|'transcribing'|'result'|'error'|'need_model'

export function VoiceOverlay(){
  const {settings,set,go,goSettings,setEditTask,reload,run,toast}=useApp()
  const [open,setOpen]=useState(false)
  const [stage,setStage]=useState<Stage>('idle')
  const [level,setLevel]=useState(0)
  const [transcript,setTranscript]=useState('')
  const [action,setAction]=useState<VoiceAction|null>(null)
  const [err,setErr]=useState('')
  const [errKind,setErrKind]=useState<string|null>(null)
  const [undo,setUndo]=useState<any>(null)
  const [statusMsg,setStatusMsg]=useState('')
  const [dlPct,setDlPct]=useState<number|null>(null)
  const [typed,setTyped]=useState('')

  const heldRef=useRef(false)
  const openRef=useRef(open)
  openRef.current=open
  const stageRef=useRef(stage)
  stageRef.current=stage
  const actionRef=useRef<VoiceAction|null>(action)
  actionRef.current=action

  const speak=useCallback((text:string)=>{
    if(settings.voiceSpeak!==false&&text){api.voiceSpeak(text).catch(()=>{})}
  },[settings.voiceSpeak])

  const executeDirect=useCallback(async(a:VoiceAction)=>{
    switch(a.kind){
      case 'open_task':
        go('tasks')
        if(a.payload?.id)setEditTask(a.payload.id)
        setStatusMsg(a.message);speak(a.spoken);break
      case 'list_tasks':
      case 'show_overdue':
        go('tasks');setStatusMsg(a.message);speak(a.spoken);break
      case 'open_notes':
        go('notes');setStatusMsg(a.message);speak(a.spoken);break
      case 'open_mail':
        go('mail');setStatusMsg(a.message);speak(a.spoken);break
      case 'open_home':
        go('home');setStatusMsg(a.message);speak(a.spoken);break
      case 'open_files':
        go('files');setStatusMsg(a.message);speak(a.spoken);break
      case 'open_wallpapers':
        go('wallpapers');setStatusMsg(a.message);speak(a.spoken);break
      case 'open_focus':
        go('focus');setStatusMsg(a.message);speak(a.spoken);break
      case 'open_settings':
        go('settings');setStatusMsg(a.message);speak(a.spoken);break
      case 'start_focus':
        focus.start();go('focus');setStatusMsg(a.message);speak(a.spoken);break
      case 'show_calendar':
      case 'find_event':
        go('calendar');setStatusMsg(a.message);speak(a.spoken);break
      case 'open_desktop':
        if(a.payload?.target)await api.voiceExecuteAction(a.kind,a.payload)
        setStatusMsg(a.message);speak(a.spoken);break
      case 'open_target':
        if(String(a.payload?.target??'').startsWith('startapp:'))await api.voiceExecuteAction('open_desktop',{target:a.payload.target,label:a.payload.title})
        else if(a.payload?.target)await run(api.open(a.payload.target))
        setStatusMsg(a.message);speak(a.spoken);break
      case 'ai_turn':{
        const t=a.payload as AiTurn
        if(t?.openTargets?.length){for(const tg of t.openTargets)await run(api.open(tg))}
        if(t?.startFocusMins){focus.start();go('focus')}
        else if(t?.navigatePage)go(t.navigatePage as Page)
        if(t?.steps?.some(s=>s.op==='create_task'||s.op==='complete_task'))reload('task')
        if(t?.steps?.some(s=>s.op==='create_note'))reload('note')
        const firstUndo=t?.steps?.find(s=>s.undo)?.undo
        if(firstUndo)setUndo(firstUndo)
        setStatusMsg(a.message);speak(a.spoken);break
      }
      case 'cancel':
        setStatusMsg('Cancelled.');speak('Cancelled.');break
      default:
        setStatusMsg(a.message);speak(a.spoken);break
    }
  },[go,setEditTask,run,speak,reload])

  const applyChoice=useCallback(async(idx:number)=>{
    const cur=actionRef.current
    if(!cur||cur.kind!=='choose')return
    const m=cur.candidates[idx]
    if(!m)return
    const targetKind=cur.payload?.actionKind as string
    const extra=cur.payload?.extra??{}
    if(targetKind==='open_task'){
      const a:VoiceAction={...cur,kind:'open_task',confirm:false,payload:{id:m.id,title:m.title},message:`Opening task "${m.title}".`,spoken:'Opening your task.',candidates:[m]}
      setAction(a);await executeDirect(a)
    }else if(targetKind==='open_target'){
      const a:VoiceAction={...cur,kind:'open_target',confirm:false,payload:{id:m.id,title:m.title,target:m.target},message:`Opening "${m.title}".`,spoken:`Opening ${m.title}.`,candidates:[m]}
      setAction(a);await executeDirect(a)
    }else if(targetKind==='complete_task'){
      setAction({...cur,kind:'complete_task',confirm:true,payload:{id:m.id,title:m.title},message:`Mark "${m.title}" as complete?`,spoken:`Confirm to mark ${m.title} as complete.`,candidates:[m]})
    }else if(targetKind==='snooze_task'){
      setAction({...cur,kind:'snooze_task',confirm:true,payload:{id:m.id,title:m.title,...extra},message:`Snooze "${m.title}"?`,spoken:`Confirm to snooze ${m.title}.`,candidates:[m]})
    }
  },[executeDirect])

  const confirmAction=useCallback(async()=>{
    if(!action||!action.confirm)return
    try{
      const r=await api.voiceExecuteConfirmed(action.kind,action.payload)
      setStatusMsg(r.message)
      setUndo(r.undo)
      setAction({...action,confirm:false,message:r.message})
      speak(r.spoken)
      if(action.kind==='create_note')reload('note')
      else reload('task')
    }catch(e){
      setErr(errMsg(e));setStage('error')
    }
  },[action,reload,speak])

  const doUndo=useCallback(async()=>{
    if(!undo)return
    try{
      const m=await api.voiceUndo(undo)
      setUndo(null);setStatusMsg(m);toast(m,'ok');reload('task');reload('note')
    }catch(e){toast(errMsg(e),'err')}
  },[undo,toast,reload])

  const cancelAll=useCallback(async()=>{
    heldRef.current=false
    await api.voiceCancel().catch(()=>{})
    setLevel(0);setOpen(false);setStage('idle');setAction(null);setTranscript('');setErr('');setStatusMsg('');setUndo(null)
  },[])

  const startHold=useCallback(async(vadMode=false)=>{
    if(heldRef.current)return
    heldRef.current=true
    setOpen(true);setErr('');setErrKind(null);setStatusMsg('');setUndo(null)
    if(actionRef.current?.kind!=='choose')setAction(null)
    try{
      const models=await api.voiceModels()
      const anyReady=models.some(m=>m.downloaded)
      if(!anyReady){
        heldRef.current=false
        setStage('need_model')
        return
      }
      const ms:MicStatus=await api.voiceMicStatus()
      if(!ms.available){
        heldRef.current=false
        setErr(ms.message);setErrKind(ms.errorKind??'device_error');setStage('error')
        return
      }
      setTranscript('');setStage('listening')
      if(vadMode)await api.voiceStartVad()
      else await api.voiceStart()
    }catch(e){
      heldRef.current=false
      const msg=errMsg(e)
      setErr(msg)
      setErrKind(msg.toLowerCase().includes('privacy')?'permission_denied':msg.toLowerCase().includes('no microphone')?'no_microphone':'device_error')
      setStage('error')
    }
  },[])

  const stopHold=useCallback(async()=>{
    if(!heldRef.current)return
    heldRef.current=false
    setStage('transcribing');setLevel(0)
    try{
      const choosing=actionRef.current?.kind==='choose'
      const res=await api.voiceStopAndResolve(choosing)
      if(res.cancelled){cancelAll();return}
      setTranscript(res.transcript??'')
      if(typeof res.choice==='number'){
        setStage('result')
        await applyChoice(res.choice)
        return
      }
      if(res.action){
        setStatusMsg('');setAction(res.action);setStage('result')
        if(!res.action.confirm&&res.action.kind!=='choose'){
          await executeDirect(res.action)
        }else if(res.action.kind==='choose'||res.action.confirm){
          speak(res.action.spoken)
        }
      }
    }catch(e){
      setErr(errMsg(e));setStage('error')
    }
  },[cancelAll,applyChoice,executeDirect,speak])

  const submitTyped=useCallback(async()=>{
    const t=typed.trim()
    if(!t)return
    setTyped('');setOpen(true);setTranscript(t);setErr('');setUndo(null);setStage('transcribing')
    try{
      const a=await api.voiceResolveText(t)
      setStatusMsg('');setAction(a);setStage('result')
      if(!a.confirm&&a.kind!=='choose')await executeDirect(a)
      else speak(a.spoken)
    }catch(e){setErr(errMsg(e));setStage('error')}
  },[typed,executeDirect,speak])

  const downloadTiny=useCallback(async()=>{
    setDlPct(0)
    try{
      await api.voiceModelDownload('tiny_en')
      set('voiceModel','tiny_en')
      setDlPct(null);setStage('idle');toast('Speech model downloaded and verified.','ok')
    }catch(e){
      setDlPct(null);setErr(errMsg(e));setStage('error')
    }
  },[toast,set])

  // Keep refs updated so Tauri/window listeners NEVER teardown mid-keypress!
  const handlersRef=useRef({startHold,stopHold,cancelAll,executeDirect,speak})
  handlersRef.current={startHold,stopHold,cancelAll,executeDirect,speak}

  useEffect(()=>{
    const offs=[
      listen('voice-hotkey',e=>{
        if(e?.state==='pressed')handlersRef.current.startHold(false)
        else if(e?.state==='released')handlersRef.current.stopHold()
      }),
      listen('voice-level',e=>{if(typeof e?.level==='number')setLevel(e.level)}),
      listen('voice-state',e=>{if(e?.stage==='transcribing')setStage('transcribing')}),
      listen('voice-vad-ready',()=>{handlersRef.current.stopHold()}),
      listen('voice-download-progress',e=>{if((e?.id==='tiny_en'||e?.id==='base')&&e?.total)setDlPct(Math.round((e.got/e.total)*100))}),
      listen('voice-wake-detected',()=>{setOpen(true);setTranscript('');setAction(null);setErr('');setStatusMsg('');setStage('listening')}),
      listen('voice-wake-idle',()=>{if(!heldRef.current&&stageRef.current==='listening')setStage('idle')}),
      listen('voice-wake-error',e=>{
        heldRef.current=false
        setOpen(true);setErr(e?.message||'Wake voice error');setErrKind('device_error');setStage('error')
      }),
      listen('voice-wake-result',e=>{
        setOpen(true);setTranscript(e?.transcript??'')
        if(e?.action){
          setStatusMsg('');setAction(e.action);setStage('result')
          if(!e.action.confirm&&e.action.kind!=='choose')handlersRef.current.executeDirect(e.action)
          else handlersRef.current.speak(e.action.spoken)
        }
      }),
    ]
    const onDown=()=>handlersRef.current.startHold(false)
    const onUp=()=>handlersRef.current.stopHold()
    const onOpen=()=>{setOpen(true);if(stageRef.current==='idle')setStage('result')}
    const onKey=(e:KeyboardEvent)=>{if(e.key==='Escape'&&openRef.current)handlersRef.current.cancelAll()}
    window.addEventListener('voice-ptt-down',onDown)
    window.addEventListener('voice-ptt-up',onUp)
    window.addEventListener('voice-open',onOpen)
    window.addEventListener('keydown',onKey)
    return()=>{
      offs.forEach(o=>o())
      window.removeEventListener('voice-ptt-down',onDown)
      window.removeEventListener('voice-ptt-up',onUp)
      window.removeEventListener('voice-open',onOpen)
      window.removeEventListener('keydown',onKey)
    }
  },[])

  if(!open)return null
  const sc=settings.voiceShortcut||'Ctrl+Shift+Space'
  const speaking=settings.voiceSpeak!==false

  return <div role="dialog" aria-label="Voice assistant" className="solid pop fixed bottom-6 left-1/2 z-[65] w-[min(540px,94vw)] -translate-x-1/2 p-4 shadow-2xl">
    <div className="mb-2.5 flex items-center gap-2.5">
      <button className={cn('grid h-10 w-10 flex-none place-items-center rounded-full border-0 text-white transition',stage==='listening'?'bg-red-500 scale-105':'bg-blue-600 hover:bg-blue-500')} aria-label="Click or hold to speak" title="Click to speak (auto-stops when you pause) or hold" onClick={()=>{if(stage==='listening')stopHold();else startHold(true)}}>
        {stage==='transcribing'?<Loader2 size={18} className="animate-spin"/>:stage==='error'?<MicOff size={18}/>:<Mic size={18}/>}
      </button>
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2 text-[14px] font-semibold">
          {stage==='listening'?'Listening… speak now':stage==='transcribing'?'Thinking…':stage==='need_model'?'Speech model needed':stage==='error'?'Voice issue':action?.intentLabel||'Desktop Assistant'}
        </div>
        <div className="t3 text-[12px]">Click mic to talk, or hold <kbd className="rounded px-1 py-0.5 text-[11px]" style={{background:'var(--card2)'}}>{sc}</kbd></div>
      </div>
      <button className="btn !px-2.5 !py-1 text-[12px]" title="Open full Assistant chat" onClick={()=>{setOpen(false);go('assistant')}}><Sparkles size={14}/>Chat</button>
      <button className="ib" aria-label={speaking?'Mute voice replies':'Turn on voice replies'} title={speaking?'Voice replies on':'Voice replies off'} onClick={()=>set('voiceSpeak',!speaking)}>{speaking?<Volume2 size={17}/>:<VolumeX size={17}/>}</button>
      <button className="ib" aria-label="Voice settings" title="Voice settings" onClick={()=>{setOpen(false);goSettings('voice')}}><Gear size={16}/></button>
      <button className="ib" aria-label="Cancel voice command" onClick={cancelAll}><X size={17}/></button>
    </div>

    {stage==='listening'&&<div className="mb-3 h-2 w-full overflow-hidden rounded-full" style={{background:'var(--card2)'}}><div className="h-full rounded-full bg-red-500 transition-[width] duration-75" style={{width:`${Math.max(8,Math.round(level*100))}%`}}/></div>}

    {stage==='need_model'&&<div className="rounded-xl p-3 text-[13px]" style={{background:'var(--card2)'}}>
      <p className="m-0 mb-2">Download the fast <b>Tiny English</b> speech model (78 MB, SHA-256 verified) to transcribe commands locally in under a second.</p>
      {dlPct!==null?<div className="h-2 w-full overflow-hidden rounded-full bg-black/20"><div className="h-full bg-blue-500 transition-[width]" style={{width:`${dlPct}%`}}/></div>:
      <div className="flex flex-wrap gap-2"><button className="btn btn-p" onClick={downloadTiny}><Download size={14}/>Download Tiny (78 MB)</button><button className="btn" onClick={()=>{setOpen(false);goSettings('voice')}}>Open Voice settings</button></div>}
    </div>}

    {stage==='error'&&<div className="rounded-xl p-3 text-[13px]" style={{background:'rgba(239,68,68,.12)',border:'1px solid rgba(239,68,68,.3)'}}>
      <div className="flex items-start gap-2"><AlertTriangle size={16} className="mt-0.5 flex-none text-red-400"/><span>{err}</span></div>
      {(errKind==='permission_denied'||errKind==='no_microphone')&&<button className="btn mt-2.5" onClick={()=>api.voiceOpenMicSettings().catch(()=>{})}>Open Windows Microphone Settings</button>}
    </div>}

    {(transcript||statusMsg||action)&&stage!=='error'&&stage!=='need_model'&&<div className="space-y-2">
      {transcript&&<div className="rounded-lg px-3 py-2 text-[13.5px]" style={{background:'var(--card2)'}}><span className="t3 mr-1.5 text-[11px] uppercase">Heard</span>“{transcript}”</div>}
      {(action?.message||statusMsg)&&<div className={cn('text-[13.5px]',action?.kind==='blocked'&&'text-amber-400')}>{statusMsg||action?.message}</div>}

      {action?.kind==='ai_turn'&&(action.payload as AiTurn)?.steps?.length>0&&<div className="flex flex-wrap gap-1.5">
        {(action.payload as AiTurn).steps.map((st,i)=><span key={i} className="chip text-emerald-300">✓ {st.label}</span>)}
      </div>}

      {action?.kind==='choose'&&action.candidates.length>0&&<div className="space-y-1.5 pt-1">
        {action.candidates.map((m,i)=><button key={m.id+i} className="row w-full border text-left" style={{borderColor:'var(--bd)',background:'var(--card2)'}} onClick={()=>applyChoice(i)}>
          <span className="grid h-6 w-6 flex-none place-items-center rounded-full bg-blue-600 text-[12px] font-bold text-white">{i+1}</span>
          <span className="min-w-0 flex-1"><div className="truncate font-medium">{m.title}</div>{m.subtitle&&<div className="t3 truncate text-[12px]">{m.subtitle}</div>}</span>
        </button>)}
      </div>}

      {action?.kind==='search_files'&&action.candidates.length>0&&<div className="space-y-1.5 pt-1">
        {action.candidates.slice(0,5).map(m=><button key={m.id} className="row w-full border text-left" style={{borderColor:'var(--bd)',background:'var(--card2)'}} onClick={()=>{if(m.target)run(api.open(m.target))}}>
          <span className="min-w-0 flex-1"><div className="truncate font-medium">{m.title}</div><div className="t3 truncate text-[12px]">{m.subtitle}</div></span>
        </button>)}
      </div>}

      {action?.confirm&&<div className="flex items-center gap-2 pt-1">
        <button className="btn btn-p" onClick={confirmAction}><Check size={15}/>Confirm</button>
        <button className="btn" onClick={cancelAll}>Cancel</button>
      </div>}

      {undo&&!action?.confirm&&<div className="flex items-center gap-2 pt-1">
        <button className="btn" onClick={doUndo}><Undo2 size={14}/>Undo</button>
      </div>}
    </div>}

    <form className="mt-3 flex gap-2 border-t pt-2.5" style={{borderColor:'var(--bd)'}} onSubmit={e=>{e.preventDefault();submitTyped()}}>
      <input className="input !py-1.5 text-[13px]" placeholder='Ask or command (e.g. "Open Gmail", "What is on my day?")…' value={typed} onChange={e=>setTyped(e.target.value)} aria-label="Type a voice command"/>
      <button className="btn" type="submit">Run</button>
    </form>
  </div>
}

export function VoiceCheckModal({onClose}:{onClose:()=>void}){
  const {set,toast}=useApp()
  const [prompts,setPrompts]=useState<VoiceCheckPrompt[]>([])
  const [models,setModels]=useState<VoiceModel[]>([])
  const [idx,setIdx]=useState(0)
  const [busy,setBusy]=useState(false)
  const [holding,setHolding]=useState(false)
  const [rows,setRows]=useState<VoiceCheckResult[][]>([])
  const [err,setErr]=useState('')

  useEffect(()=>{
    api.voiceCheckPrompts().then(setPrompts).catch(()=>{})
    api.voiceModels().then(ms=>setModels(ms.filter(m=>m.downloaded))).catch(()=>{})
  },[])

  const done=prompts.length>0&&idx>=prompts.length
  const cur=prompts[idx]

  const start=async()=>{
    if(holding||busy||!cur)return
    setErr('')
    try{
      await api.voiceStart()
      setHolding(true)
    }catch(e){setErr(errMsg(e))}
  }

  const stop=async()=>{
    if(!holding)return
    setHolding(false);setBusy(true)
    try{
      const ids=models.map(m=>m.id)
      const res=await api.voiceStopForCheck(idx,ids)
      setRows(r=>[...r,res])
      setIdx(i=>i+1)
    }catch(e){setErr(errMsg(e))}
    setBusy(false)
  }

  const scores=models.map(m=>{
    const hits=rows.filter(r=>r.find(x=>x.modelId===m.id)?.understood).length
    return {model:m,hits}
  })
  const best=[...scores].sort((a,b)=>b.hits-a.hits||((a.model.id==='tiny_en')?-1:1))[0]

  return <Modal title="Check my voice" onClose={onClose} w={560} foot={<button className="btn" onClick={onClose}>Close</button>}>
    <p className="t2 mt-0 mb-3 text-[13px]">Say 10 short commands aloud. MyDesktop Ultra tests every downloaded speech model on your voice and recommends the one that understands you best.</p>
    {models.length===0?<div className="rounded-xl p-3 text-[13px]" style={{background:'var(--card2)'}}>Download at least one speech model first in <b>Settings &gt; Voice</b>.</div>:
    !done&&cur?<div className="space-y-3">
      <div className="flex items-center justify-between text-[12px]"><span className="t2">Command {idx+1} of {prompts.length}</span><span className="t3">Testing: {models.map(m=>m.name).join(', ')}</span></div>
      <div className="rounded-xl p-5 text-center text-[20px] font-semibold" style={{background:'var(--card2)'}}>“{cur.prompt}”</div>
      <div className="flex justify-center">
        <button className={cn('btn !rounded-full !px-6 !py-3 text-[15px]',holding?'bg-red-500 text-white':'btn-p')} disabled={busy} onPointerDown={start} onPointerUp={stop} onPointerLeave={()=>{if(holding)stop()}}>
          {busy?<><Loader2 size={17} className="animate-spin"/>Checking…</>:holding?<><Mic size={17}/>Release when finished</>:<><Mic size={17}/>Hold to say command</>}
        </button>
      </div>
      {err&&<div className="text-[13px] text-red-400">{err}</div>}
      <div className="flex justify-between text-[12px]"><button className="btn !py-1 !text-[12px]" onClick={()=>{setRows(r=>[...r,[]]);setIdx(i=>i+1)}}>Skip</button><span className="t3">Release to score this phrase</span></div>
    </div>:<div className="space-y-3">
      <div className="grid gap-2 sm:grid-cols-2">
        {scores.map(s=><div key={s.model.id} className="rounded-xl p-3" style={{background:'var(--card2)',border:best?.model.id===s.model.id?'1px solid #3b82f6':'1px solid transparent'}}>
          <div className="font-semibold">{s.model.name}</div>
          <div className="text-[22px] font-bold">{s.hits} / {prompts.length}</div>
          <div className="t3 text-[12px]">{best?.model.id===s.model.id?'Recommended':'Compared'}</div>
        </div>)}
      </div>
      {best&&<button className="btn btn-p" onClick={()=>{set('voiceModel',best.model.id);toast(`Now using ${best.model.name}`,'ok');onClose()}}>Use recommended: {best.model.name}</button>}
      <div className="scroll max-h-[220px] space-y-1.5 pt-2 text-[12.5px]">
        {rows.map((r,i)=><div key={i} className="rounded-lg p-2" style={{background:'var(--card2)'}}>
          <div className="font-medium">{i+1}. {prompts[i]?.prompt}</div>
          {r.length===0?<div className="t3">Skipped</div>:r.map(x=><div key={x.modelId} className={x.understood?'text-emerald-400':'text-amber-400'}>{x.modelId}: “{x.transcript||'(nothing heard)'}” — {x.understood?'understood':'missed'}</div>)}
        </div>)}
      </div>
    </div>}
  </Modal>
}
