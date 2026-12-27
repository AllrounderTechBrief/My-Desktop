import {useState} from 'react'
import {useApp} from '../lib/store'
import {api,errMsg} from '../lib/api'

const SITES:[string,string][]=[['chatgpt','ChatGPT'],['gemini','Gemini'],['copilot','Copilot'],['claude','Claude']]

/** Copies the text and opens the user's own AI in their browser. Ultra sends nothing. */
export function OwnAi({text}:{text:string}){
  const {toast}=useApp()
  const [t,setT]=useState(()=>{try{return localStorage.getItem('ownAi')||'chatgpt'}catch{return 'chatgpt'}})
  const name=SITES.find(s=>s[0]===t)?.[1]??t
  const go=async()=>{try{try{localStorage.setItem('ownAi',t)}catch{}await api.askOwnAi(t,text);toast(`Text copied. In ${name}, press Ctrl+V and send it yourself.`,'ok')}catch(e){toast(errMsg(e),'err')}}
  return <span className="inline-flex items-center gap-1" title={`Copies the text and opens ${name} under your own account. Ultra sends nothing.`}>
    <select aria-label="Your own AI" className="input !w-auto !py-1 text-[12.5px]" value={t} onChange={e=>setT(e.target.value)}>{SITES.map(([k,l])=><option key={k} value={k}>{l}</option>)}</select>
    <button className="btn" disabled={!text.trim()} onClick={go}>Ask my own AI</button>
  </span>
}
