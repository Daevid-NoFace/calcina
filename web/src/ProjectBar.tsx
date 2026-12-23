import { useEffect, useRef, useState } from 'react'
import { useLang, useT } from './i18n'
import { Icon } from './Icon'

function Language() {
  const { lang, setLang } = useLang()
  const t = useT()
  return <label className="app-language">
    <select aria-label={t.langLabel} value={lang} onChange={e => setLang(e.target.value as typeof lang)}>
      <option value="es" lang="es">ES</option><option value="en" lang="en">EN</option>
    </select>
    <Icon name="down" size={12} />
  </label>
}

export function ProjectBar({ disabled, linkDisabled, saveDisabled, copied, onOpen, onSave, onCopy, title, compact }: {
  disabled: boolean
  linkDisabled: boolean
  saveDisabled: boolean
  copied: boolean
  onOpen: (file: File) => void
  onSave: () => void
  onCopy: () => void
  title: string
  compact: boolean
}) {
  const t = useT()
  const p = t.builder.project
  const input = useRef<HTMLInputElement>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const menu = useRef<HTMLDivElement>(null)
  const [open, setOpen] = useState(false)
  const close = () => {
    setOpen(false)
    trigger.current?.focus()
  }
  useEffect(() => {
    if (!open) return
    const dismiss = (e: Event) => {
      if (!menu.current?.contains(e.target as Node)) setOpen(false)
    }
    document.addEventListener('pointerdown', dismiss)
    document.addEventListener('focusin', dismiss)
    return () => {
      document.removeEventListener('pointerdown', dismiss)
      document.removeEventListener('focusin', dismiss)
    }
  }, [open])
  return <>
    {!compact && <Language />}
    <div className="app-project" ref={menu} onKeyDown={e => { if (e.key === 'Escape' && open) close() }}>
      <input ref={input} type="file" accept=".json,.zip,application/json,application/zip" hidden onChange={e => {
        const f = e.target.files?.[0]
        e.target.value = ''
        if (f) onOpen(f)
      }} />
      <button ref={trigger} className="icon-button" aria-label={p.group} title={p.group}
        aria-expanded={open} onClick={() => setOpen(!open)}><Icon name={compact ? 'more' : 'folder'} /></button>
      {open && <div role="group" aria-label={p.group} className="app-menu">
        <strong>{title || t.shell.untitled}</strong>
        <button disabled={disabled} onClick={() => { close(); input.current?.click() }}><Icon name="folder" />{p.open}</button>
        <button disabled={saveDisabled} title={saveDisabled ? p.saveBlocked : undefined}
          onClick={() => { close(); onSave() }}><Icon name="save" />{p.save}</button>
        <button disabled={disabled || linkDisabled} onClick={() => { close(); onCopy() }}><Icon name="link" />{p.copyLink}</button>
        {compact && <div>{t.langLabel}<Language /></div>}
      </div>}
      <span role="status" className={copied ? 'app-toast' : 'sr-only'}>{copied ? p.linkCopied : ''}</span>
    </div>
  </>
}
