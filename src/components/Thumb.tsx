import {useState} from 'react'
import {wallSrc,type WallItem} from '../lib/api'
import {colorFor} from '../lib/util'
export function Thumb({w,className='',thumb=true}:{w:WallItem;className?:string;thumb?:boolean}){const [bad,setBad]=useState(false);const c=colorFor(w.title)
  return bad?<div className={'h-full w-full '+className} style={{background:`linear-gradient(135deg,${c},#1e293b)`}}/>:<img src={wallSrc(w,thumb)} alt={w.title} loading="lazy" draggable={false} className={'h-full w-full object-cover '+className} onError={()=>setBad(true)}/>}
