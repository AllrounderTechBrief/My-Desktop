import {useCallback,useEffect,useState,useSyncExternalStore} from 'react'
import {api,listen,errMsg,type CalEvent} from './api'
import {useApp} from './store'
import {fromYmd,ymd,addDays,sod} from './util'
export const evStart=(e:CalEvent)=>e.allDay?fromYmd(e.start.slice(0,10)):new Date(e.start)
export const evEnd=(e:CalEvent)=>e.allDay?fromYmd(e.end.slice(0,10)):new Date(e.end)
export const evOnDay=(e:CalEvent,d:Date)=>{const s=sod(evStart(e)),en=evEnd(e),n=sod(d);if(e.allDay)return n>=s&&(en>s?n<en:+n===+s);const last=sod(new Date(+en-1));return n>=s&&n<=(last<s?s:last)}
export function useEvents(from:Date,to:Date){
  const {toast,accounts}=useApp();const [ev,setEv]=useState<CalEvent[]>([]);const [loading,setL]=useState(true);const k=from.getTime()+'-'+to.getTime()
  const load=useCallback(()=>{api.cal(from.toISOString(),to.toISOString()).then(e=>{setEv(e);setL(false)}).catch(e=>{setL(false);toast(errMsg(e),'err')})},[k])
  useEffect(()=>{load();return listen('cal-changed',load)},[load])
  return {events:ev,loading,reload:load,accounts}
}
export const monthRange=(d:Date)=>({from:addDays(new Date(d.getFullYear(),d.getMonth(),1),-7),to:addDays(new Date(d.getFullYear(),d.getMonth()+1,1),7)})
export const dayRange=(n:number)=>{const f=sod(new Date());return{from:f,to:addDays(f,n)}}
export {ymd}
// focus timer (shared by widget and page)
type FS={mode:'focus'|'break';running:boolean;endAt:number;left:number;total:number;foc:number;brk:number}
let fs:FS={mode:'focus',running:false,endAt:0,left:25*60,total:25*60,foc:25,brk:5},subs=new Set<()=>void>(),tm:any=null,onDone:(m:string)=>void=()=>{}
const emit=()=>{fs={...fs};subs.forEach(f=>f())}
const tick=()=>{if(!fs.running)return;fs.left=Math.max(0,Math.round((fs.endAt-Date.now())/1000));if(fs.left<=0){const was=fs.mode;fs.running=false;clearInterval(tm);fs.mode=was==='focus'?'break':'focus';fs.total=fs.left=(was==='focus'?fs.brk:fs.foc)*60;onDone(was==='focus'?'Focus session complete. Time for a break.':'Break over. Ready to focus?')}emit()}

export const focus={
  use:()=>useSyncExternalStore(f=>{subs.add(f);return()=>subs.delete(f)},()=>fs),
  setOnDone:(f:(m:string)=>void)=>{onDone=f},
  start(){if(fs.running)return;fs.running=true;fs.endAt=Date.now()+fs.left*1000;clearInterval(tm);tm=setInterval(tick,500);emit()},
  pause(){fs.running=false;clearInterval(tm);emit()},
  reset(){fs.running=false;clearInterval(tm);fs.left=fs.total=(fs.mode==='focus'?fs.foc:fs.brk)*60;emit()},
  config(foc:number,brk:number){fs.foc=foc;fs.brk=brk;if(!fs.running){fs.left=fs.total=(fs.mode==='focus'?foc:brk)*60;emit()}},
  switch(m:'focus'|'break'){fs.mode=m;fs.running=false;clearInterval(tm);fs.left=fs.total=(m==='focus'?fs.foc:fs.brk)*60;emit()},
}
