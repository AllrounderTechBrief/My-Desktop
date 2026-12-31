import {useEffect} from 'react'
import {getVersion} from '@tauri-apps/api/app'
import {useApp} from '../lib/store'
import {EARLY,keepNow} from '../lib/plans'
/** The one place for Early Access wording in the app. */
export const TAGLINE='Intelligence, built into your day.'
export const EA={badge:'Free Early Access',head:'Your everyday AI productivity companion.',
  body:'Experience My Desktop Hub and explore its productivity features at no cost during Early Access.',
  later:'We may introduce paid plans or optional premium features in the future. Any changes to pricing or feature availability will be communicated clearly before they take effect.',
  pay:'No payment details required. No automatic charges.'}
export const EaBadge=()=><span className="inline-block rounded-full px-2.5 py-1 text-[12px] font-semibold text-white" style={{background:'#2f5bea'}}>{EA.badge}</span>
export function EarlyAccessCard(){return EARLY?<section aria-label="Early Access" className="mb-4 rounded-xl p-4" style={{background:'var(--card2)'}}><EaBadge/><h3 className="mt-2.5 mb-1 text-[17px] font-semibold">{EA.head}</h3><p className="t2 m-0 text-[13.5px]">{EA.body}</p><p className="t2 mt-2 mb-0 text-[13.5px]">{EA.later}</p><p className="mt-2 mb-0 text-[13.5px] font-medium">{EA.pay}</p></section>:null}
/** Runs once: notes what this person had during Early Access. Kept on this PC and in backups. */
export function EarlyAccessRecord(){const {settings,set}=useApp();useEffect(()=>{if(EARLY&&!settings.earlyAccess)getVersion().catch(()=>'').then(v=>set('earlyAccess',keepNow(v??'')))},[]);return null}// eslint-disable-line
export const PlanNotice=()=><div className="glass m-6 p-6"><h2 className="m-0 text-[18px] font-semibold">This page is in another plan</h2><p className="t2 mb-0">Your data is safe and stays on this PC. Plans and prices are on mydesktophub.thestreamic.in.</p></div>
