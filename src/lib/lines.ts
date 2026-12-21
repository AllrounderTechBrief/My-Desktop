import type {Note} from './api'
export type Line=Note['checklist'][number]
const MARK=/^\s*(?:[-*•‣▪◦–]|\[[ xX]?\]|☐|☑|\d{1,3}[.)])\s+/
/** Turns pasted text into checklist lines. Short unlisted lines among list items or sentences become headings. */
export function toLines(text:string):Line[]{
  const raw=text.replace(/\r/g,'').split('\n').map(l=>l.trim()).filter(Boolean)
  const listed=raw.some(l=>MARK.test(l)),ended=raw.filter(l=>/[.!?]$/.test(l)).length>=raw.length/2
  return raw.map(l=>{
    const md=/^#{1,6}\s+/.test(l)||/^\*\*[^*]+\*\*:?$/.test(l),isItem=MARK.test(l),done=/^\s*(?:[-*]\s*)?(?:\[[xX]\]|☑)/.test(l)
    let t=l.replace(MARK,'').replace(MARK,'').replace(/^#{1,6}\s+/,'').replace(/\*\*/g,'').trim()
    const head=md||(raw.length>1&&!isItem&&t.length<=40&&(/:$/.test(t)||((listed||ended)&&!/[.!?]$/.test(t))))
    if(head)t=t.replace(/:$/,'')
    return head?{text:t,done:false,head:true}:{text:t,done}
  }).filter(l=>l.text)
}
/** Splits one squashed paragraph back into lines, at list numbers and sentence ends. */
export const splitLong=(t:string)=>toLines(t.replace(/\s+(?=\d{1,2}[.)]\s+\S)/g,'\n').replace(/(?<=[a-z0-9)\]"'][.!?])\s+(?=["'(]?[A-Z])/g,(m,i,s)=>/(?:^|\n)\s*\d{1,2}\.$/.test(s.slice(0,i))?m:'\n'))
export const isLong=(t:string)=>t.length>120&&splitLong(t).length>1
