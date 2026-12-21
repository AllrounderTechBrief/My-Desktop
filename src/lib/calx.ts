import {useCallback,useEffect,useMemo,useState,type CSSProperties} from 'react'
import {api,listen,errMsg,type CalEvent,type Provider} from './api'
import {useApp} from './store'
import {ymdOf,addYmd,dayStart,wallMin,hm,zoneAbbr,defaultTz,validTz} from './tz'
import {fmtDay,fromYmd} from './util'
export const PROV:Record<Provider,string>={google:'Google',microsoft:'Microsoft 365',ics:'Calendar link'}
export const COL_FALLBACK='#3b82f6'
export const useTz=()=>{const {settings}=useApp();return validTz(settings.calTz)?settings.calTz as string:defaultTz(settings.city)}
export interface Filters{cats:string[];link:boolean;tasks:boolean}
export const useFilters=()=>{const {settings,set}=useApp();const f:Filters={cats:[],link:false,tasks:true,...(settings.calFilters||{})};return [f,(p:Partial<Filters>)=>set('calFilters',{...f,...p})] as const}
/** Events between two calendar days (inclusive, 'YYYY-MM-DD' in the calendar zone). */
export function useCalEvents(first:string,last:string,tz:string){
  const {toast}=useApp();const [events,setEv]=useState<CalEvent[]>([]);const [loading,setL]=useState(true);const k=first+last+tz
  const load=useCallback(()=>{api.cal(dayStart(first,tz).toISOString(),dayStart(addYmd(last,1),tz).toISOString()).then(e=>{setEv(e);setL(false)}).catch(e=>{setL(false);toast(errMsg(e),'err')})},[k])// eslint-disable-line
  useEffect(()=>{load();return listen('cal-changed',load)},[load])
  return {events,loading,reload:load}}
export const evFirst=(e:CalEvent,tz:string)=>e.allDay?e.start.slice(0,10):ymdOf(e.start,tz)
export const evLast=(e:CalEvent,tz:string)=>{if(e.allDay){const f=e.start.slice(0,10),l=addYmd(e.end.slice(0,10),-1);return l<f?f:l}const s=+new Date(e.start),en=+new Date(e.end);return ymdOf(en>s?en-1:en,tz)}
export const evOn=(e:CalEvent,d:string,tz:string)=>d>=evFirst(e,tz)&&d<=evLast(e,tz)
export const evKey=(e:CalEvent)=>`${e.accountId}|${e.calendarId}|${e.id??''}|${e.start}`
export const byStart=(a:CalEvent,b:CalEvent)=>a.start.localeCompare(b.start)||a.title.localeCompare(b.title)
export function applyFilters(ev:CalEvent[],f:Filters){return ev.filter(e=>(!f.cats.length||e.categories.some(c=>f.cats.includes(c)))&&(!f.link||!!e.joinUrl))}
/** Minutes from midnight (wall clock in tz) that an event covers on day d, clamped to the day. */
export const dayMins=(e:CalEvent,d:string,tz:string)=>{const s=evFirst(e,tz)===d?wallMin(e.start,tz):0;const en=evLast(e,tz)===d?wallMin(Math.max(+new Date(e.end)-1,+new Date(e.start)),tz)+1:1440;return[s,Math.max(en,s+15)] as const}
/** Side-by-side columns for overlapping events. */
export function layout(items:{s:number;e:number}[]){
  const idx=items.map((_,i)=>i).sort((a,b)=>items[a].s-items[b].s||items[b].e-items[a].e),out:{col:number;cols:number}[]=items.map(()=>({col:0,cols:1}))
  let cluster:number[]=[],ends:number[]=[],cEnd=-1
  const close=()=>{const n=ends.length;cluster.forEach(i=>out[i].cols=n);cluster=[];ends=[]}
  for(const i of idx){const it=items[i];if(cluster.length&&it.s>=cEnd)close()
    let c=ends.findIndex(x=>x<=it.s);if(c<0){c=ends.length;ends.push(0)}ends[c]=it.e;out[i].col=c;cluster.push(i);cEnd=cluster.length===1?it.e:Math.max(cEnd,it.e)}
  close();return out}
export const JOIN:Record<string,string>={teams:'Join Teams meeting',meet:'Join Google Meet',zoom:'Join Zoom meeting',other:'Join meeting'}
export const joinLabel=(e:CalEvent)=>JOIN[e.joinKind??'other']??JOIN.other
/** Join buttons in agenda/widget rows: from 10 minutes before the start until the end. */
export const joinNow=(e:CalEvent,now=Date.now())=>!!e.joinUrl&&!e.allDay&&now>=+new Date(e.start)-6e5&&now<=+new Date(e.end)
export const fmtYmd=(s:string)=>fmtDay(fromYmd(s))
export function fmtRange(e:CalEvent,tz:string){
  if(e.allDay){const f=e.start.slice(0,10),l=evLast(e,tz);return l>f?`${fmtYmd(f)} to ${fmtYmd(l)} (all day)`:`${fmtYmd(f)} (all day)`}
  const f=evFirst(e,tz),l=evLast(e,tz),s=new Date(e.start),en=new Date(e.end),z=zoneAbbr(s,tz)
  return f===l?`${fmtYmd(f)}, ${hm(s,tz)} to ${hm(en,tz)} ${z}`:`${fmtYmd(f)} ${hm(s,tz)} to ${fmtYmd(l)} ${hm(en,tz)} ${z}`}
export const plain=(s?:string|null)=>{if(!s)return'';if(!/<\/?[a-z!][^>]*>/i.test(s))return s.trim();try{const d=new DOMParser().parseFromString(s.replace(/<br\s*\/?>|<\/p>|<\/div>/gi,'\n'),'text/html');d.querySelectorAll('style,script,head').forEach(n=>n.remove());return(d.body.textContent||'').replace(/\n{3,}/g,'\n\n').trim()}catch{return s.replace(/<[^>]*>/g,'')}}
/** Colours, labels and tooltips per event. */
export function useCalMeta(){
  const {accounts,cals}=useApp();const tz=useTz()
  return useMemo(()=>{const acct=(id:string)=>accounts.find(a=>a.id===id),cal=(a:string,c:string)=>cals.find(x=>x.accountId===a&&x.id===c)
    const name=(id:string)=>{const a=acct(id);return a?.label||a?.email||'Account'}
    const color=(e:{accountId:string})=>acct(e.accountId)?.color??COL_FALLBACK
    const calName=(a:string,c:string)=>cal(a,c)?.name??''
    const full=(e:CalEvent)=>`${PROV[e.provider]} - ${name(e.accountId)}${calName(e.accountId,e.calendarId)?` - ${calName(e.accountId,e.calendarId)}`:''}`
    const also=(e:CalEvent)=>e.also.map(o=>`${name(o.accountId)}${calName(o.accountId,o.calendarId)?` (${calName(o.accountId,o.calendarId)})`:''}`)
    const tip=(e:CalEvent)=>`${e.title}\n${fmtRange(e,tz)}\n${full(e)}${e.also.length?`\nAlso in: ${also(e).join(', ')}`:''}${e.location?`\n${e.location}`:''}`
    return{tz,acct,cal,name,color,calName,full,also,tip}},[accounts,cals,tz])}
export const evStyle=(c:string,status?:string|null):CSSProperties=>({background:status==='tentative'?`repeating-linear-gradient(135deg,${c}44 0 6px,${c}14 6px 12px)`:c+'33',borderLeft:`3px solid ${c}`,opacity:status==='declined'?.5:1,textDecoration:status==='declined'?'line-through':undefined})
