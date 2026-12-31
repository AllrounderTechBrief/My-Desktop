(()=>{const $=s=>document.querySelector(s),$$=s=>[...document.querySelectorAll(s)],calm=matchMedia('(prefers-reduced-motion: reduce)').matches
const seen=(el,fn,t=.35)=>new IntersectionObserver(l=>l.forEach(e=>fn(e.isIntersecting)),{threshold:t}).observe(el)
// real app clips play only while visible; the button stops one for good
$$('.clip').forEach(c=>{const v=c.querySelector('video'),b=c.querySelector('button'),s=()=>{c.classList.toggle('stop',v.paused);b.setAttribute('aria-label',v.paused?'Play this video':'Pause this video')}
  v.addEventListener('play',s);v.addEventListener('pause',s);b.addEventListener('click',()=>{if(v.paused){delete v.dataset.off;v.play()}else{v.dataset.off=1;v.pause()}})
  if(calm){v.dataset.off=1;v.removeAttribute('autoplay');v.pause()}s();seen(c,on=>{if(v.dataset.off)return;on?v.play().catch(()=>{}):v.pause()},.5)})

// highlights rail
{const rail=$('#rail'),cards=[...rail.children],dots=[...$('#dots').children],play=$('#rplay');let auto=!calm,vis=false,i=0
const show=()=>{dots.forEach((d,k)=>d.setAttribute('aria-current',k===i));play.classList.toggle('stop',!auto);play.setAttribute('aria-label',auto?'Stop moving through the highlights':'Move through the highlights')}
const go=k=>{i=(k+cards.length)%cards.length;rail.scrollTo({left:cards[i].offsetLeft-cards[0].offsetLeft,behavior:calm?'auto':'smooth'});show()}
let st;rail.addEventListener('scroll',()=>{clearTimeout(st);st=setTimeout(()=>{const x=rail.scrollLeft+cards[0].offsetLeft;i=cards.reduce((a,c,k)=>Math.abs(c.offsetLeft-x)<Math.abs(cards[a].offsetLeft-x)?k:a,0);if(rail.scrollLeft+rail.clientWidth>=rail.scrollWidth-4)i=cards.length-1;show()},90)},{passive:true})
dots.forEach((d,k)=>d.addEventListener('click',()=>{auto=false;go(k)}));play.addEventListener('click',()=>{auto=!auto;show()})
for(const e of ['pointerdown','keydown','wheel'])rail.addEventListener(e,()=>{auto=false;show()},{passive:true})
seen(rail,v=>vis=v,.4);setInterval(()=>{if(auto&&vis&&!document.hidden)go(i+1)},8000);show()}

// raw video to publish pack: one number, p from 0 to 1, draws everything
{const F=$('#flow'),fr=$('#fr'),tr=$('#tr'),head=$('#head'),scrub=$('#scrub'),bars=[...$('#wave').children],words=[...$('#cap').children],pack=$$('.pack li'),steps=$$('.steps button'),play=$('#fplay'),read=$('#read'),crop=$('.crop'),flash=$('#flash')
const S=[0,.13,.31,.49,.66,.8,1],c01=x=>Math.max(0,Math.min(1,x)),e=x=>{x=c01(x);return x<.5?4*x*x*x:1-(-2*x+2)**3/2},seg=(a,b,p)=>c01((p-a)/(b-a))
const low=bars.map((_,i)=>.1+.16*Math.abs(Math.sin(i*1.7)*Math.cos(i*.6))+(i%11===4?.5:0)),good=bars.map((_,i)=>.42+.4*Math.abs(Math.sin(i*.9+.4)*Math.cos(i*.31)))
let p=calm?1:0,run=!calm,vis=false,last=0,rest=0
const draw=()=>{const k=p>=1?5:S.findIndex((a,i)=>p>=a&&p<S[i+1])
  F.dataset.step=k;const v=e(seg(S[2]+.03,S[2]+.12,p)),w=100-68.36*v;fr.style.width=w+'%';fr.style.borderRadius=(1.6+.6*v)+'cqw'
  crop.style.opacity=e(seg(S[2],S[2]+.03,p))*(1-e(seg(S[2]+.12,S[2]+.15,p)))
  tr.setAttribute('transform',`translate(${330+p*690} 516)`)
  const a=e(seg(S[1]+.03,S[2]-.03,p)),wo=e(seg(S[1]-.02,S[1]+.02,p))*(1-e(seg(S[2]-.02,S[2]+.01,p)));$('#wave').style.opacity=wo
  bars.forEach((b,i)=>{const h=low[i]+(good[i]-low[i])*e(a*1.6-i/44*.6);b.style.transform=`scaleY(${h})`;b.style.background=a*1.6-i/44*.6>.5?'#ffbf5f':'#fff'})
  words.forEach((x,i)=>{const t=S[3]+.02+i*.035;x.style.opacity=e(seg(t,t+.02,p));x.style.color=p>=t+.035||p<t?'':'#ffbf5f'})
  flash.style.opacity=p>S[4]&&p<S[4]+.05?1-seg(S[4],S[4]+.05,p):0
  read.textContent=['Raw video, 12:40. Quiet sound.',`Loudness ${Math.round(-27+13*a)} LUFS`,v<.5?'16:9, wide':'9:16, vertical','Captions from your own words','Thumbnail saved at 0:12','Title 38 of 100. Tags 214 of 500.'][k]
  const at=[S[1]-.02,S[2]-.02,S[3]-.02,S[4]-.02,S[4]+.05,S[5]+.07];pack.forEach((l,i)=>l.classList.toggle('on',p>=at[i]));F.classList.toggle('fin',p>=.93)
  steps.forEach((b,i)=>b.setAttribute('aria-current',i===k?'step':'false'));head.style.left=p*100+'%';if(document.activeElement!==scrub||run)scrub.value=Math.round(p*1000);scrub.setAttribute('aria-valuetext',steps[k].querySelector('strong').textContent)
  play.classList.toggle('stop',!run);play.setAttribute('aria-label',run?'Pause the animation':'Play the animation')}
const tick=t=>{const d=Math.min(60,t-last);last=t;if(run&&vis){if(p>=1){rest+=d;if(rest>3200){p=0;rest=0}}else p=Math.min(1,p+d/21000);draw()}requestAnimationFrame(tick)}
scrub.addEventListener('input',()=>{run=false;p=scrub.value/1000;draw()});play.addEventListener('click',()=>{run=!run;if(run&&p>=1)p=0;draw()})
steps.forEach((b,i)=>b.addEventListener('click',()=>{run=false;p=[.1,.27,.46,.63,.74,1][i];draw()}));seen(F,v=>vis=v,.25);draw();requestAnimationFrame(tick)}

// type and see
{const box=$('#typed'),btns=$$('.chips button');let tm;btns.forEach((b,i)=>b.addEventListener('click',()=>{clearInterval(tm);btns.forEach(x=>x.setAttribute('aria-pressed',x===b));$$('.res').forEach(r=>r.hidden=true);const t=b.textContent;let n=calm?t.length:0;const s=()=>{box.textContent=t.slice(0,n);if(n++>=t.length){clearInterval(tm);$(`[data-r="${i}"]`).hidden=false}};s();tm=setInterval(s,28)}))}

const f=$('#ef'),m=$('#msg'),say=(t,k)=>{m.textContent=t;m.className=k||''}
f.addEventListener('submit',async ev=>{ev.preventDefault();const em=$('#em'),pr=$('#pr'),mail=em.value.trim()
  if(!mail||!em.checkValidity()){say('Please check your email address.','bad');em.focus();return}
  if(!pr.checked){say('Please tick the box so we may email you.','bad');pr.focus();return}
  if(location.hostname!=='mydesktophub.thestreamic.in'){say('This is a preview, so nothing was sent.','bad');return}
  const b=f.querySelector('button');b.disabled=true;say('Sending…')
  try{const r=await fetch('https://mydesktop-beta-signup.itabmum.workers.dev/',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({email:mail,privacy:true,version:'2.0',website:$('#hp').value})});if(!r.ok)throw 0;f.reset();say('Thank you. You are on the early access list.','good')}
  catch{say('That did not send. Please write to feedback@thestreamic.in instead.','bad')}b.disabled=false})
const c=$('#ck');let was=0;try{was=localStorage.getItem('mdh_cookie_note')}catch{}
if(!was){c.hidden=false;c.querySelector('button').addEventListener('click',()=>{c.hidden=true;try{localStorage.setItem('mdh_cookie_note','1')}catch{}})}
})()
