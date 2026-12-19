import {Folder,Code,Video,Image,Plane,Cloud,Wrench,Globe,AppWindow,Mail,Music,BookOpen,Briefcase,Camera,Gamepad2,Link} from 'lucide-react'
import {colorFor} from '../lib/util'
export const ICONS:Record<string,any>={folder:Folder,code:Code,video:Video,image:Image,plane:Plane,cloud:Cloud,wrench:Wrench,globe:Globe,app:AppWindow,mail:Mail,music:Music,book:BookOpen,work:Briefcase,camera:Camera,game:Gamepad2,link:Link}
export function SIcon({name,label,size=26}:{name?:string;label:string;size?:number}){const I=name&&ICONS[name];return I?<I size={size} style={{color:colorFor(label)}}/>:<span className="grid place-items-center rounded-lg font-bold text-white" style={{width:size,height:size,background:colorFor(label),fontSize:size*.5}}>{(label[0]||'?').toUpperCase()}</span>}
