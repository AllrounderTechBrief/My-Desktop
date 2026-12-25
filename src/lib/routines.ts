import {api,errMsg} from './api'
import {focus} from './hooks'
import type {Page} from './store'

export type StepKind='app'|'site'|'path'|'layout'|'focus'|'page'
export interface RStep{kind:StepKind;target?:string;label:string}
/** at: run by itself at time HH:MM on these weekdays (0 = Sunday). Pro feature, free during early access. */
export interface Routine{id:string;name:string;steps:RStep[];at?:{time:string;days:number[];on:boolean}|null}
const sleep=(ms:number)=>new Promise(r=>setTimeout(r,ms))

/** Finds a routine the user named, e.g. "run start work" or "start my morning routine". */
export function matchRoutine(text:string,list:Routine[]):Routine|undefined{
  const t=text.toLowerCase().replace(/[.!?]+$/,'').trim()
  const m=t.match(/^(?:please\s+)?(?:run|start|do|open|launch)\s+(?:my\s+|the\s+)?(.+?)(?:\s+routine)?$/)
  if(!m)return
  return list.find(r=>r.name.trim().toLowerCase()===m[1].trim())
}

/** Runs each step in order. Only the user's own saved steps; nothing is deleted or sent. */
export async function runRoutine(r:Routine,ctx:{go:(p:Page)=>void;toast:(m:string,k?:'ok'|'err'|'info')=>void}){
  let done=0
  for(const s of r.steps){
    try{
      if(s.kind==='app'&&s.target)await api.voiceExecuteAction('open_desktop',{target:s.target,label:s.label})
      else if((s.kind==='site'||s.kind==='path')&&s.target)await api.open(s.target)
      else if(s.kind==='layout'&&s.target){try{sessionStorage.setItem('mdh_apply_preset',s.target)}catch{};ctx.go('layouts')}
      else if(s.kind==='focus'){focus.start();ctx.go('focus')}
      else if(s.kind==='page'&&s.target)ctx.go(s.target as Page)
      done++
    }catch(e){ctx.toast(`${s.label}: ${errMsg(e)}`,'err')}
    await sleep(s.kind==='app'?2500:800)
  }
  ctx.toast(`Routine "${r.name}": ${done} of ${r.steps.length} steps done`,done===r.steps.length?'ok':'err')
}
