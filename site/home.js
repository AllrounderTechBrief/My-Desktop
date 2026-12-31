(()=>{const $=s=>document.querySelector(s),calm=matchMedia('(prefers-reduced-motion: reduce)').matches
// clips play only while you can see them; the button stops one for good
const io=new IntersectionObserver(l=>l.forEach(({target:v,isIntersecting:i})=>{if(v.dataset.off)return;i?v.play().catch(()=>{}):v.pause()}),{threshold:.35})
document.querySelectorAll('.clip').forEach(c=>{const v=c.querySelector('video'),b=c.querySelector('button'),s=()=>{c.classList.toggle('stop',v.paused);b.setAttribute('aria-label',v.paused?'Play this video':'Pause this video')}
  v.addEventListener('play',s);v.addEventListener('pause',s);b.addEventListener('click',()=>{if(v.paused){delete v.dataset.off;v.play()}else{v.dataset.off=1;v.pause()}})
  if(calm){v.dataset.off=1;v.removeAttribute('autoplay');v.pause()}s();io.observe(v)})
const f=$('#ef'),m=$('#msg'),say=(t,k)=>{m.textContent=t;m.className=k||''}
f.addEventListener('submit',async e=>{e.preventDefault();const em=$('#em'),pr=$('#pr'),mail=em.value.trim()
  if(!mail||!em.checkValidity()){say('Please check your email address.','bad');em.focus();return}
  if(!pr.checked){say('Please tick the box so we may email you.','bad');pr.focus();return}
  if(location.hostname!=='mydesktophub.thestreamic.in'){say('This is a preview, so nothing was sent.','bad');return}
  const b=f.querySelector('button');b.disabled=true;say('Sending…')
  try{const r=await fetch('https://mydesktop-beta-signup.itabmum.workers.dev/',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({email:mail,privacy:true,version:'2.0',website:$('#hp').value})});if(!r.ok)throw 0;f.reset();say('Thank you. You are on the early access list.','good')}
  catch{say('That did not send. Please write to feedback@thestreamic.in instead.','bad')}b.disabled=false})
const c=$('#ck');let seen=0;try{seen=localStorage.getItem('mdh_cookie_note')}catch{}
if(!seen){c.hidden=false;c.querySelector('button').addEventListener('click',()=>{c.hidden=true;try{localStorage.setItem('mdh_cookie_note','1')}catch{}})}
})()
