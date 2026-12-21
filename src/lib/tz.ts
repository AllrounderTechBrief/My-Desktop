// Time-zone helpers. Intl only, no libraries. Erasable TypeScript only so node can run the self-check.
const cache=new Map<string,Intl.DateTimeFormat>()
const fmt=(tz:string)=>{let f=cache.get(tz);if(!f){f=new Intl.DateTimeFormat('en-GB',{timeZone:tz,hourCycle:'h23',year:'numeric',month:'2-digit',day:'2-digit',hour:'2-digit',minute:'2-digit',second:'2-digit'});cache.set(tz,f)}return f}
type T=Date|number|string
export interface Parts{y:number;m:number;d:number;h:number;mi:number;s:number;dow:number}
/** Wall-clock parts of an instant in a zone. dow: 0=Sunday. */
export function parts(t:T,tz:string):Parts{
  const o:Record<string,number>={};for(const p of fmt(tz).formatToParts(new Date(t)))if(p.type!=='literal')o[p.type]=+p.value
  return{y:o.year,m:o.month,d:o.day,h:o.hour%24,mi:o.minute,s:o.second,dow:new Date(Date.UTC(o.year,o.month-1,o.day)).getUTCDay()}}
/** Zone offset from UTC in minutes at an instant (Dublin: 0 in winter, 60 in summer). */
export function offsetMin(t:T,tz:string):number{const p=parts(t,tz),ms=Math.floor(+new Date(t)/1000)*1000;return Math.round((Date.UTC(p.y,p.m-1,p.d,p.h,p.mi,p.s)-ms)/6e4)}
/** The instant at which the wall clock in `tz` shows y-m-d h:mi. A time skipped by DST moves forward. */
export function zonedToUtc(y:number,m:number,d:number,h:number,mi:number,tz:string):Date{
  const g=Date.UTC(y,m-1,d,h,mi);let t=g-offsetMin(g,tz)*6e4;t=g-offsetMin(t,tz)*6e4;return new Date(t)}
const p2=(n:number)=>String(n).padStart(2,'0')
export const ymdOf=(t:T,tz:string)=>{const p=parts(t,tz);return`${p.y}-${p2(p.m)}-${p2(p.d)}`}
const split=(s:string)=>s.split('-').map(Number) as [number,number,number]
export const addYmd=(s:string,n:number)=>{const [y,m,d]=split(s);const x=new Date(Date.UTC(y,m-1,d+n));return`${x.getUTCFullYear()}-${p2(x.getUTCMonth()+1)}-${p2(x.getUTCDate())}`}
export const dowOf=(s:string)=>{const [y,m,d]=split(s);return new Date(Date.UTC(y,m-1,d)).getUTCDay()}
export const diffYmd=(a:string,b:string)=>{const [y,m,d]=split(a),[y2,m2,d2]=split(b);return Math.round((Date.UTC(y2,m2-1,d2)-Date.UTC(y,m-1,d))/864e5)}
/** Monday on or before the date. */
export const weekStart=(s:string)=>addYmd(s,-((dowOf(s)+6)%7))
/** Start of the calendar day in tz (a day can be 23 or 25 hours long across DST). */
export const dayStart=(s:string,tz:string)=>{const [y,m,d]=split(s);return zonedToUtc(y,m,d,0,0,tz)}
/** Wall-clock minutes since midnight (0-1439) of an instant in tz. */
export const wallMin=(t:T,tz:string)=>{const p=parts(t,tz);return p.h*60+p.mi}
export const hm=(t:T,tz:string)=>{const p=parts(t,tz);return`${p2(p.h)}:${p2(p.mi)}`}
export const hmToMin=(s:string)=>{const [h,m]=s.split(':').map(Number);return h*60+m}
/** Instant for a 'YYYY-MM-DD' and 'HH:MM' typed in the calendar zone. */
export const fromWall=(date:string,time:string,tz:string)=>{const [y,m,d]=split(date),[h,mi]=time.split(':').map(Number);return zonedToUtc(y,m,d,h,mi,tz)}
export const zoneAbbr=(t:T,tz:string)=>new Intl.DateTimeFormat('en-GB',{timeZone:tz,timeZoneName:'short'}).formatToParts(new Date(t)).find(p=>p.type==='timeZoneName')?.value??tz
export const validTz=(tz:unknown):tz is string=>{if(typeof tz!=='string'||!tz)return false;try{fmt(tz);return true}catch{return false}}
export const systemTz=()=>Intl.DateTimeFormat().resolvedOptions().timeZone||'UTC'
/** Default calendar zone: Europe/Dublin when the weather city is in Ireland, else the system zone. */
export const defaultTz=(city?:{name?:string}|null)=>/,\s*(IE|IRL|Ireland|Éire)\s*$/i.test(city?.name??'')?'Europe/Dublin':systemTz()
export const zoneList=():string[]=>{const f=(Intl as any).supportedValuesOf;try{const l:string[]=f?f.call(Intl,'timeZone'):[];if(l.length)return l.includes('UTC')?l:[...l,'UTC']}catch{}return['Europe/Dublin','Europe/London','Europe/Paris','Europe/Berlin','America/New_York','America/Chicago','America/Los_Angeles','Asia/Kolkata','Asia/Tokyo','Australia/Sydney','UTC']}
