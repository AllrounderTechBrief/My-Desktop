import {useEffect,useRef,type ReactNode,type CSSProperties} from 'react'
import {X} from 'lucide-react'
import {cn,colorFor} from '../lib/util'
export function useEsc(fn:()=>void,on=true){useEffect(()=>{if(!on)return;const h=(e:KeyboardEvent)=>{if(e.key==='Escape'){e.stopPropagation();fn()}};window.addEventListener('keydown',h);return()=>window.removeEventListener('keydown',h)},[fn,on])}
export function Modal({title,onClose,children,w=480,foot}:{title:string;onClose:()=>void;children:ReactNode;w?:number;foot?:ReactNode}){
  useEsc(onClose);const r=useRef<HTMLDivElement>(null);useEffect(()=>{r.current?.querySelector<HTMLElement>('input,textarea,select')?.focus()},[])
  return <div className="fixed inset-0 z-50 grid place-items-center bg-black/50 fade" onMouseDown={e=>e.target===e.currentTarget&&onClose()}>
    <div ref={r} role="dialog" aria-modal="true" aria-label={title} className="solid pop flex max-h-[88vh] flex-col" style={{width:`min(${w}px,94vw)`}}>
      <div className="flex items-center justify-between px-5 pt-4 pb-2"><h2 className="m-0 text-[17px] font-semibold">{title}</h2><button className="ib" aria-label="Close" onClick={onClose}><X size={18}/></button></div>
      <div className="scroll flex-1 px-5 pb-4">{children}</div>
      {foot&&<div className="flex items-center justify-end gap-2 border-t px-5 py-3" style={{borderColor:'var(--bd)'}}>{foot}</div>}
    </div></div>}
export function Drawer({title,onClose,children,foot}:{title:string;onClose:()=>void;children:ReactNode;foot?:ReactNode}){
  useEsc(onClose)
  return <div className="fixed inset-0 z-50 bg-black/40 fade" onMouseDown={e=>e.target===e.currentTarget&&onClose()}>
    <aside role="dialog" aria-modal="true" aria-label={title} className="solid absolute top-0 right-0 bottom-0 flex w-[min(420px,100vw)] flex-col !rounded-r-none" style={{animation:'slide .22s ease-out'}}>
      <div className="flex items-center justify-between px-5 pt-4 pb-2"><h2 className="m-0 text-[17px] font-semibold">{title}</h2><button className="ib" aria-label="Close" onClick={onClose}><X size={18}/></button></div>
      <div className="scroll flex-1 px-5 pb-4">{children}</div>
      {foot&&<div className="flex items-center justify-between gap-2 border-t px-5 py-3" style={{borderColor:'var(--bd)'}}>{foot}</div>}
    </aside></div>}
export const Field=({label,children,className}:{label:string;children:ReactNode;className?:string})=><label className={cn('mb-3 block',className)}><span className="t2 mb-1 block text-[12px] font-medium">{label}</span>{children}</label>
export const Switch=({on,onChange,label}:{on:boolean;onChange:(b:boolean)=>void;label:string})=><button role="switch" aria-checked={on} aria-label={label} className="sw" onClick={()=>onChange(!on)}/>
export function Avatar({name,color,size=36}:{name:string;color?:string;size?:number}){const l=(name.match(/[A-Za-z0-9]/)?.[0]??'?').toUpperCase();return <span aria-hidden className="grid flex-none place-items-center rounded-full font-bold text-white" style={{width:size,height:size,background:color||colorFor(name),fontSize:size*.42}}>{l}</span>}
export function Card({title,icon,actions,children,className,style,pad=true,...rest}:{title?:string;icon?:ReactNode;actions?:ReactNode;children:ReactNode;className?:string;style?:CSSProperties;pad?:boolean}&Record<string,any>){
  return <section aria-label={title} className={cn('glass flex min-h-0 flex-col overflow-hidden',className)} style={style} {...rest}>
    {title&&<header className="flex flex-none items-center gap-2.5 px-4 pt-3 pb-1.5">{icon}<h3 className="m-0 flex-1 truncate text-[16px] font-semibold">{title}</h3>{actions}</header>}
    <div className={cn('min-h-0 flex-1',pad&&'px-4 pb-3')}>{children}</div></section>}
export const Empty=({icon,title,text,action}:{icon?:ReactNode;title:string;text?:string;action?:ReactNode})=><div className="t2 flex h-full min-h-[90px] flex-col items-center justify-center gap-1.5 p-3 text-center">{icon&&<div className="t3">{icon}</div>}<div className="font-medium" style={{color:'var(--tx)'}}>{title}</div>{text&&<div className="max-w-[300px] text-[13px]">{text}</div>}{action&&<div className="mt-1.5">{action}</div>}</div>
export const IconTile=({color,children,size=28}:{color:string;children:ReactNode;size?:number})=><span className="tile" style={{background:color,width:size,height:size}}>{children}</span>
export const Pri=({p}:{p:'H'|'M'|'L'})=><span className={`pri-${p} rounded-full px-2 py-0.5 text-[11px] font-semibold`}>{p==='H'?'High':p==='M'?'Medium':'Low'}</span>
export function Confirm({msg,onYes,onNo,yes='Delete'}:{msg:string;onYes:()=>void;onNo:()=>void;yes?:string}){return <Modal title="Are you sure?" onClose={onNo} w={380} foot={<><button className="btn" onClick={onNo}>Cancel</button><button className="btn btn-p" style={{background:'#dc2626'}} onClick={onYes}>{yes}</button></>}><p className="t2 m-0 pt-1">{msg}</p></Modal>}

/** AI answers use **bold**, # headings and * bullets. Shown as text only, never as HTML. */
export const Rich=({t}:{t:string})=><>{t.replace(/^#{1,6}\s+(.+)$/gm,'**$1**').replace(/^(\s*)[*-]\s+/gm,'$1• ').split(/(\*\*[^*\n]+\*\*)/g).map((x,i)=>/^\*\*[^*\n]+\*\*$/.test(x)?<b key={i}>{x.slice(2,-2).replace(/^\*\*|\*\*$/g,'')}</b>:x)}</>
