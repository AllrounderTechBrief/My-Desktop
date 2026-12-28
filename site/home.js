(()=>{
const $=s=>document.querySelector(s),$$=s=>[...document.querySelectorAll(s)]
// film
const film=$('#film'),skies=$$('.sky'),scenes=$$('.sc'),hours=$$('.day .h'),pp=$('#pp'),still=matchMedia('(prefers-reduced-motion:reduce)').matches,LEN=9000
let cur=0,t=0,last=0,playing=!still,seen=true
const say=scenes.map(s=>s.querySelector('[data-say]'))
const icon=()=>{pp.setAttribute('aria-label',playing?'Pause the film':'Play the film');pp.firstElementChild.innerHTML=playing?'<path d="M3 1h4v14H3zM9 1h4v14H9z"/>':'<path d="M3 1l11 7-11 7z"/>'}
const paint=()=>{const full=say[cur].dataset.say;say[cur].textContent=still||!playing&&t===0?full:full.slice(0,Math.max(0,Math.floor((t-350)/52)));hours.forEach((h,i)=>h.style.setProperty('--f',i===cur?(still?1:t/LEN):0));const f=$('#foc');if(cur===1&&!still)f.textContent=t>4200?`24:${String(59-Math.floor((t-4200)/1000)).padStart(2,'0')}`:'25:00'}
const go=i=>{scenes[cur].classList.remove('on');skies[cur].classList.remove('on');cur=i;t=0;scenes[i].classList.add('on');skies[i].classList.add('on');hours.forEach((h,k)=>h.setAttribute('aria-pressed',k===i));paint()}
const tick=n=>{const d=Math.min(60,n-last);last=n;if(playing&&seen&&!document.hidden){t+=d;if(t>=LEN)go((cur+1)%4);else paint()}requestAnimationFrame(tick)}
hours.forEach((h,i)=>h.addEventListener('click',()=>go(i)))
pp.addEventListener('click',()=>{playing=!playing;icon()});if(still)pp.hidden=true
new IntersectionObserver(e=>{seen=e[0].isIntersecting}).observe(film);icon();paint();if(!still)requestAnimationFrame(n=>{last=n;tick(n)})
// our other apps: LazyReader stays first, the rest change places on each visit
const mix=$$('.ad.mix'),deck=mix.map(x=>x.innerHTML).sort(()=>Math.random()-.5);mix.forEach((x,i)=>x.innerHTML=deck[i])
// agreement, then download
const BASE='https://github.com/AllrounderTechBrief/My-Desktop/releases/download/',FILES={beta:BASE+'ultra-v1.3.2/MyDesktopUltra-Setup.exe',classic:BASE+'v2.3.6/MyDesktopHub-Setup.exe'}
const MAILER='https://mydesktop-beta-signup.itabmum.workers.dev/',LIVE=location.hostname==='mydesktophub.thestreamic.in'
const dlg=$('#terms'),form=$('#tf'),ok=$('#ok'),ag=$('#ag'),em=$('#em'),pr=$('#pr'),e1=$('#e1'),e2=$('#e2');let file='beta'
$$('[data-get]').forEach(b=>b.addEventListener('click',e=>{e.preventDefault();file=b.dataset.get||'beta';form.hidden=false;ok.hidden=true;form.reset();e1.textContent=e2.textContent='';dlg.showModal()}))
$$('[data-close]').forEach(b=>b.addEventListener('click',()=>dlg.close()))
form.addEventListener('submit',async e=>{e.preventDefault();e1.textContent=e2.textContent=''
  if(!ag.checked){e1.textContent='Tick this box to accept the terms and download.';ag.focus();return}
  const mail=em.value.trim()
  if(mail&&!em.checkValidity()){e2.textContent='Check the email address, or leave it empty.';em.focus();return}
  if(mail&&!pr.checked){e2.textContent='Tick this box so we may use your email, or leave the email empty.';pr.focus();return}
  if(!mail&&pr.checked){e2.textContent='Add your email, or untick this box.';em.focus();return}
  const hp=$('#hp').value;form.hidden=true;ok.hidden=false;$('#okh').focus();const m=$('#okm');m.textContent=''
  if(!LIVE){$('#okh').textContent='Preview only';$('#oks').textContent='On the live website the download starts here.';if(mail)m.textContent='Your email was not sent from this preview.';return}
  $('#oks').innerHTML='If nothing happens, <a>click here to download</a>.';$('#oks a').href=FILES[file];const a=document.createElement('a');a.href=FILES[file];document.body.append(a);a.click();a.remove()
  if(!mail)return
  m.textContent='Sending your email address…'
  try{const r=await fetch(MAILER,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({email:mail,privacy:true,version:'2.3',website:hp})});if(!r.ok)throw 0;m.textContent='Thank you. You are on the beta news list.'}
  catch{m.textContent='Your email address could not be sent. Please write to feedback@thestreamic.in instead.'}})
})()
