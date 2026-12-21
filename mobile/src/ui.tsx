import { useEffect, useState, type ReactNode } from 'react'
import { X } from 'lucide-react'
import { idbStore, onLocalChange } from './db'
import type { Row } from './sync'

export function useRows() {
  const [rows, setRows] = useState<Row[]>([])
  useEffect(() => {
    let on = true
    const load = () => void idbStore.all().then((r) => on && setRows(r))
    load(); const off = onLocalChange(load)
    return () => { on = false; off() }
  }, [])
  return rows
}
export function Sheet({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  useEffect(() => { const k = (e: KeyboardEvent) => e.key === 'Escape' && onClose(); addEventListener('keydown', k); return () => removeEventListener('keydown', k) }, [onClose])
  return (
    <div className="scrim" onClick={onClose}>
      <div className="sheet glass" role="dialog" aria-label={title} onClick={(e) => e.stopPropagation()}>
        <div className="sheet-h"><div className="grab" /><h2>{title}</h2><button className="icon" aria-label="Close" onClick={onClose}><X size={20} /></button></div>
        <div className="sheet-b">{children}</div>
      </div>
    </div>
  )
}
export const Field = ({ label, children }: { label: string; children: ReactNode }) => <label className="field"><span>{label}</span>{children}</label>
export const Empty = ({ text }: { text: string }) => <p className="empty">{text}</p>
