import {useState} from 'react'
import {ShieldCheck,ExternalLink} from 'lucide-react'
import {useApp} from '../lib/store'
import {api} from '../lib/api'

/** Bump when the EULA, Privacy Notice or AI Notice changes in a way users must accept again. */
export const LEGAL_VERSION='2.3'
export interface LegalRecord{version:string;at:string;region:string;lang:string;adult:boolean;privacy:boolean;updates:boolean}

const SUMMARY:Record<string,string[]>={
  en:['Your data stays on this PC. No account, no ads, no tracking.','Mail is read-only. The app never sends, deletes or moves email.','AI (Beta) is off until you add your own AI key. Only text you choose is sent, and you see it first.','Keep backups, and check AI answers before you rely on them.','You can see, export or delete your data any time (Settings → Privacy and Backup).','The app is free and provided as it is. If you use it for business, our liability to you is excluded as far as the law allows (Licence, section 20). Consumer rights stay as the law gives them.'],
  hi:['आपका डेटा इसी PC पर रहता है। कोई अकाउंट नहीं, कोई विज्ञापन नहीं, कोई ट्रैकिंग नहीं।','ईमेल सिर्फ़ पढ़ा जाता है। ऐप कभी ईमेल नहीं भेजता, नहीं मिटाता, नहीं हटाता।','AI (Beta) तब तक बंद है जब तक आप अपनी AI key नहीं डालते। सिर्फ़ वही टेक्स्ट जाता है जो आप चुनते हैं, और भेजने से पहले आप उसे देखते हैं।','बैकअप रखें, और AI के जवाब पर भरोसा करने से पहले जाँच लें।','आप कभी भी अपना डेटा देख, निर्यात कर या मिटा सकते हैं (Settings → Privacy और Backup)।','ऐप मुफ़्त है और जैसा है वैसा दिया जाता है। बिज़नेस उपयोग में, क़ानून जहाँ तक अनुमति दे, हमारी ज़िम्मेदारी नहीं है (लाइसेंस, धारा 20)। उपभोक्ता के क़ानूनी अधिकार बने रहते हैं।'],
}
const T:Record<string,Record<string,string>>={
  en:{title:'Before you start',sub:'Please read and accept. Plain summary first; the full text is one click away.',adult:'I am 18 or over (or have a parent’s or guardian’s permission) and accept the Licence (EULA) and Terms.',privacy:'I have read the Privacy Notice and the AI and Acceptable Use Notice.',updates:'Optional: email me about updates. (You can say no and still use everything.)',accept:'Accept and continue',decline:'Decline and exit',region:'Your region',lang:'Notice language',note:'English text is the official version.'},
  hi:{title:'शुरू करने से पहले',sub:'कृपया पढ़ें और स्वीकार करें। पहले आसान सारांश; पूरा टेक्स्ट एक क्लिक पर।',adult:'मेरी उम्र 18 साल या उससे ज़्यादा है (या माता-पिता/अभिभावक की अनुमति है) और मैं लाइसेंस (EULA) और शर्तें स्वीकार करता/करती हूँ।',privacy:'मैंने Privacy Notice और AI व उपयोग नियम पढ़ लिए हैं।',updates:'वैकल्पिक: अपडेट के बारे में ईमेल भेजें। (मना करने पर भी सब कुछ चलेगा।)',accept:'स्वीकार करें और आगे बढ़ें',decline:'अस्वीकार करें और बंद करें',region:'आपका क्षेत्र',lang:'नोटिस की भाषा',note:'आधिकारिक संस्करण अंग्रेज़ी टेक्स्ट है।'},
}

export function needsLegal(rec:unknown){return (rec as LegalRecord|undefined)?.version!==LEGAL_VERSION}

export function LegalGate(){
  const {settings,set}=useApp()
  const prev=settings.legalAccepted as LegalRecord|undefined
  const [lang,setLang]=useState(prev?.lang??'en'),[region,setRegion]=useState(prev?.region??'eu')
  const [adult,setAdult]=useState(false),[privacy,setPrivacy]=useState(false),[updates,setUpdates]=useState(false)
  const t=T[lang]??T.en
  const open=(doc:string)=>api.legalOpen(doc).catch(()=>{})
  const accept=()=>set('legalAccepted',{version:LEGAL_VERSION,at:new Date().toISOString(),region,lang,adult,privacy,updates} satisfies LegalRecord)
  return <div className="fixed inset-0 z-[80] grid place-items-center bg-black/70 backdrop-blur-sm fade">
    <div className="solid pop scroll max-h-[92vh] w-[min(620px,94vw)] overflow-auto p-7" role="dialog" aria-modal="true" aria-labelledby="legal-title">
      <div className="mb-3 flex items-center gap-3"><ShieldCheck size={28} className="text-emerald-400"/><h2 id="legal-title" className="m-0 text-[22px]">{t.title}</h2></div>
      {prev&&<p className="mt-0 rounded-lg p-2.5 text-[13px]" style={{background:'#3b82f618',border:'1px solid #3b82f655'}}>The terms changed (version {LEGAL_VERSION}). Please read and accept them again.</p>}
      <p className="t2 mt-0 text-[14px]">{t.sub}</p>
      <ul className="m-0 mb-3 space-y-1.5 pl-5 text-[13.5px] leading-relaxed">{(SUMMARY[lang]??SUMMARY.en).map(l=><li key={l}>{l}</li>)}</ul>
      <div className="mb-3 flex flex-wrap gap-2">
        <button className="btn !py-1 text-[12.5px]" onClick={()=>open('eula')}><ExternalLink size={13}/>Licence (EULA) and Terms</button>
        <button className="btn !py-1 text-[12.5px]" onClick={()=>open('privacy')}><ExternalLink size={13}/>Privacy Notice</button>
        <button className="btn !py-1 text-[12.5px]" onClick={()=>open('ai')}><ExternalLink size={13}/>AI and Acceptable Use</button>
      </div>
      <div className="mb-3 flex flex-wrap gap-3 text-[13px]">
        <label className="flex flex-col gap-1">{t.region}<select className="input !w-auto" value={region} onChange={e=>setRegion(e.target.value)}><option value="eu">Ireland / EU</option><option value="uk">United Kingdom</option><option value="in">India</option><option value="other">Other</option></select></label>
        <label className="flex flex-col gap-1">{t.lang}<select className="input !w-auto" value={lang} onChange={e=>setLang(e.target.value)}><option value="en">English</option><option value="hi">हिन्दी (Hindi)</option></select></label>
      </div>
      {lang!=='en'&&<p className="t3 mt-0 text-[12px]">{t.note}</p>}
      <div className="space-y-2 text-[13.5px]">
        <label className="flex items-start gap-2.5"><input type="checkbox" className="mt-1 h-4 w-4 accent-blue-600" checked={adult} onChange={e=>setAdult(e.target.checked)}/>{t.adult}</label>
        <label className="flex items-start gap-2.5"><input type="checkbox" className="mt-1 h-4 w-4 accent-blue-600" checked={privacy} onChange={e=>setPrivacy(e.target.checked)}/>{t.privacy}</label>
        <label className="flex items-start gap-2.5"><input type="checkbox" className="mt-1 h-4 w-4 accent-blue-600" checked={updates} onChange={e=>setUpdates(e.target.checked)}/>{t.updates}</label>
      </div>
      <div className="mt-5 flex flex-wrap justify-end gap-2">
        <button className="btn" onClick={()=>{if(window.confirm('Close MyDesktop Ultra? You can accept the terms next time you open it.'))api.appQuit().catch(()=>{})}}>{t.decline}</button>
        <button className="btn btn-p" disabled={!adult||!privacy} onClick={accept}>{t.accept}</button>
      </div>
      <p className="t3 mb-0 mt-3 text-[11.5px]">Version {LEGAL_VERSION} · saved on this PC with the date you accepted · The Streamic, Dublin, Ireland</p>
    </div></div>
}
