import {useEffect,useState} from 'react'
import {MapPin,Link2} from 'lucide-react'
import {useApp} from '../lib/store'
import {EA,EaBadge,TAGLINE} from './EarlyAccess'
import {api,errMsg,type City} from '../lib/api'
export function Welcome(){
  const {set,go,toast}=useApp();const [step,setStep]=useState(0),[name,setName]=useState(''),[q,setQ]=useState(''),[res,setRes]=useState<City[]>([]),[city,setCity]=useState<City|null>(null)
  useEffect(()=>{if(q.trim().length<2){setRes([]);return}const t=setTimeout(()=>api.cities(q).then(setRes).catch(e=>toast(errMsg(e),'err')),300);return()=>clearTimeout(t)},[q])
  const finish=(conn:boolean)=>{if(name.trim())set('userName',name.trim());if(city)set('city',{name:`${city.name}, ${city.country}`,lat:city.lat,lon:city.lon});set('welcomed',true);if(conn)go('settings')}
  const dots=<div className="mb-4 flex justify-center gap-1.5">{[0,1,2].map(i=><i key={i} className="h-1.5 w-8 rounded-full" style={{background:i<=step?'#3b82f6':'var(--card3)'}}/>)}</div>
  return <div className="fixed inset-0 z-[65] grid place-items-center bg-black/60 backdrop-blur-sm fade"><div className="solid pop w-[min(460px,94vw)] p-7" role="dialog" aria-modal="true" aria-label="Welcome">{dots}
   {step===0&&<><img src={`${import.meta.env.BASE_URL}app-icon.svg`} alt="" width={64} height={64} className="mb-3 block"/><h2 className="m-0 text-[22px]">Welcome to My Desktop Hub</h2><p className="m-0 mt-1 text-[16px] font-medium">{TAGLINE}</p><p className="mt-2 mb-0"><EaBadge/></p><p className="t2 mt-2 mb-0 text-[13.5px]">{EA.head} {EA.pay}</p><p className="t2">What should we call you?</p><input autoFocus className="input" aria-label="Your name" placeholder="Your first name" value={name} onChange={e=>setName(e.target.value)} onKeyDown={e=>e.key==='Enter'&&setStep(1)}/></>}
   {step===1&&<><MapPin size={30} className="mb-2 text-emerald-400"/><h2 className="m-0 text-[22px]">Where are you?</h2><p className="t2">Used only for the weather. You can skip this.</p><input autoFocus className="input" aria-label="City" placeholder="Search for your city" value={city?`${city.name}, ${city.country}`:q} onChange={e=>{setCity(null);setQ(e.target.value)}}/>
    <div className="mt-1 max-h-[160px] overflow-auto">{!city&&res.map((c,i)=><button key={i} className="row w-full border-0 bg-transparent text-left" onClick={()=>setCity(c)}>{c.name}, {c.country}</button>)}</div></>}
   {step===2&&<><Link2 size={30} className="mb-2 text-red-400"/><h2 className="m-0 text-[22px]">Connect Google (optional)</h2><p className="t2">See your Gmail inboxes, calendar and tasks here, and get reminders on your phone. Takes a few minutes, with step-by-step help in Settings. You can do it later.</p></>}
   <div className="mt-5 flex justify-between"><button className="btn" onClick={()=>step===0?finish(false):setStep(step-1)}>{step===0?'Skip setup':'Back'}</button>{step<2?<button className="btn btn-p" onClick={()=>setStep(step+1)}>Next</button>:<span className="flex gap-2"><button className="btn" onClick={()=>finish(false)}>Not now</button><button className="btn btn-p" onClick={()=>finish(true)}>Connect</button></span>}</div></div></div>}
