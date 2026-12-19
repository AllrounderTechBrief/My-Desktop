import {useEffect} from 'react'
import {Play,Pause,RotateCcw} from 'lucide-react'
import {focus} from '../lib/hooks'
import {useApp} from '../lib/store'
import {fmtClock} from '../widgets/Extras'
import {cn} from '../lib/util'
export function FocusPage(){
  const f=focus.use();const {settings,set}=useApp();const foc=+settings.focusMins||25,brk=+settings.breakMins||5
  useEffect(()=>{focus.config(foc,brk)},[foc,brk])
  const pct=1-f.left/f.total,R=120,C=2*Math.PI*R
  return <div className="flex min-h-0 flex-1 items-center justify-center overflow-auto px-6 pb-4"><div className="glass flex flex-col items-center gap-4 p-8">
   <div className="flex gap-2" role="tablist">{(['focus','break'] as const).map(m=><button key={m} role="tab" aria-selected={f.mode===m} className={cn('chip',f.mode===m&&'on')} onClick={()=>focus.switch(m)}>{m==='focus'?'Focus':'Break'}</button>)}</div>
   <div className="relative grid place-items-center"><svg width="280" height="280" viewBox="0 0 280 280" aria-hidden><circle cx="140" cy="140" r={R} fill="none" stroke="var(--card3)" strokeWidth="10"/><circle cx="140" cy="140" r={R} fill="none" stroke={f.mode==='focus'?'#3b82f6':'#10b981'} strokeWidth="10" strokeLinecap="round" strokeDasharray={C} strokeDashoffset={C*(1-pct)} transform="rotate(-90 140 140)" style={{transition:'stroke-dashoffset .5s linear'}}/></svg><div className="absolute text-center"><div className="text-[56px] font-semibold tabular-nums leading-none" role="timer" aria-label={`${Math.floor(f.left/60)} minutes ${f.left%60} seconds left`}>{fmtClock(f.left)}</div><div className="t2 mt-1">{f.running?(f.mode==='focus'?'Stay focused':'Relax'):'Ready'}</div></div></div>
   <div className="flex gap-2"><button className="btn btn-p !px-6 !py-2.5" onClick={()=>f.running?focus.pause():focus.start()}>{f.running?<Pause size={18}/>:<Play size={18}/>}{f.running?'Pause':'Start'}</button><button className="btn !py-2.5" onClick={()=>focus.reset()}><RotateCcw size={16}/>Reset</button></div>
   <div className="t2 flex items-center gap-3 text-[13px]"><label>Focus min <input type="number" min={1} max={180} className="input !inline-block !w-[70px] !py-1" value={foc} onChange={e=>set('focusMins',Math.max(1,Math.min(180,+e.target.value||25)))}/></label><label>Break min <input type="number" min={1} max={60} className="input !inline-block !w-[70px] !py-1" value={brk} onChange={e=>set('breakMins',Math.max(1,Math.min(60,+e.target.value||5)))}/></label></div></div></div>}
