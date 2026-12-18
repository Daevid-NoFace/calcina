import { useRef } from 'react'
import { useT } from './i18n'

const btn =
  'inline-flex min-h-11 cursor-pointer items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3 text-[13px] font-medium text-slate-700 hover:bg-slate-50 focus-visible:outline-2 focus-visible:outline-accent disabled:cursor-not-allowed disabled:opacity-50'
const Icon = ({ d }: { d: string }) => (
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={d} /></svg>
)

/** Open / save / copy-link buttons of the section panel. */
export function ProjectBar({ disabled, linkDisabled, saveDisabled, copied, onOpen, onSave, onCopy }: {
  disabled: boolean
  linkDisabled: boolean
  /** Dimensions or duration are not numbers: saving would write zeros. */
  saveDisabled: boolean
  copied: boolean
  onOpen: (file: File) => void
  onSave: () => void
  onCopy: () => void
}) {
  const p = useT().builder.project
  const input = useRef<HTMLInputElement>(null)
  return (
    <div role="group" aria-label={p.group} className="flex flex-wrap items-center gap-2">
      <input
        ref={input}
        type="file"
        accept=".json,application/json"
        hidden
        onChange={(e) => {
          const f = e.target.files?.[0]
          e.target.value = ''
          if (f) onOpen(f)
        }}
      />
      <button type="button" disabled={disabled} className={btn} onClick={() => input.current?.click()}>
        <Icon d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
        {p.open}
      </button>
      <button type="button" disabled={saveDisabled} title={saveDisabled ? p.saveBlocked : undefined} className={btn} onClick={onSave}>
        <Icon d="M12 4v11m0 0-4-4m4 4 4-4M5 19h14" />
        {p.save}
      </button>
      <button type="button" disabled={disabled || linkDisabled} className={btn} onClick={onCopy}>
        <Icon d={copied ? 'M5 12.5 10 17.5 19 7' : 'M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1'} />
        {copied ? p.linkCopied : p.copyLink}
      </button>
      <span role="status" className="sr-only">{copied ? p.linkCopied : ''}</span>
    </div>
  )
}
