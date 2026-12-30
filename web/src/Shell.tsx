import { createContext, lazy, Suspense, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { useT } from './i18n'
import { Icon, type IconName } from './Icon'
import { Context, type Area, type Workspace } from './workspaceContext'

// The manual stays out of the first load.
// A failed download (old tab after a deploy, network down) must not reach the root error boundary.
const HelpWindow = lazy(() => import('./help/HelpWindow').catch(() => ({ default: HelpFailed })))

function HelpFailed({ onClose }: { onClose: () => void }) {
  const s = useT().shell
  return <div className="help-failed" role="alert">
    <span>{s.helpFailed}</span>
    <button type="button" className="icon-button" aria-label={s.close} title={s.close} onClick={onClose}><Icon name="close" /></button>
  </div>
}

type Slots = { action: HTMLElement | null; sidebar: HTMLElement | null; toolbar: HTMLElement | null; inspector: HTMLElement | null; timeline: HTMLElement | null }
const Targets = createContext<Slots | null>(null)

function Slot({ name, children }: { name: keyof Slots; children: ReactNode }) {
  const slots = useContext(Targets)
  if (!slots) return children
  return slots[name] && createPortal(children, slots[name])
}

export const SidebarSlot = ({ children }: { children: ReactNode }) => <Slot name="sidebar">{children}</Slot>
export const ActionSlot = ({ children }: { children: ReactNode }) => <Slot name="action">{children}</Slot>
export const ToolbarSlot = ({ children }: { children: ReactNode }) => <Slot name="toolbar">{children}</Slot>
export const Inspector = ({ children }: { children: ReactNode }) => <Slot name="inspector">{children}</Slot>
export const TimeSlot = ({ children }: { children: ReactNode }) => <Slot name="timeline">{children}</Slot>

export function Segmented<T extends string>({ label, value, options, onChange, sliding }: {
  label: string
  value: T
  sliding?: boolean
  options: readonly { value: T; label: string; icon?: IconName }[]
  onChange: (value: T) => void
}) {
  const group = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const node = group.current
    const active = node?.querySelector<HTMLButtonElement>('button[aria-pressed=true]')
    if (!sliding || !node || !active) return
    const align = () => {
      const { left, width } = active.getBoundingClientRect()
      node.style.setProperty('--tab-x', left - node.getBoundingClientRect().left + 'px')
      node.style.setProperty('--tab-width', width + 'px')
    }
    align()
    // Translated labels can move the active tab without resizing the group.
    const observer = new ResizeObserver(align)
    node.querySelectorAll('button').forEach(button => observer.observe(button))
    return () => observer.disconnect()
  }, [sliding, value])

  return <div ref={group} className={sliding ? 'segmented sliding' : 'segmented'} role="group" aria-label={label}>
    {options.map((option, i) => <button key={option.value} type="button" aria-pressed={option.value === value}
      tabIndex={option.value === value ? 0 : -1} onClick={() => onChange(option.value)} onKeyDown={e => {
        const moves: Record<string, number> = { ArrowLeft: i - 1, ArrowRight: i + 1, Home: 0, End: options.length - 1 }
        if (!(e.key in moves)) return
        e.preventDefault()
        const index = (moves[e.key] + options.length) % options.length
        onChange(options[index].value)
        e.currentTarget.parentElement?.querySelectorAll('button')[index].focus()
      }}>{option.icon && <Icon name={option.icon} size={15} />}{option.label}</button>)}
  </div>
}

function useMedia(query: string) {
  const store = useMemo(() => {
    const media = typeof matchMedia !== 'undefined' ? matchMedia(query) : null
    return {
      subscribe(notify: () => void) {
        media?.addEventListener('change', notify)
        return () => media?.removeEventListener('change', notify)
      },
      matches: () => media?.matches ?? false,
    }
  }, [query])
  return useSyncExternalStore(store.subscribe, store.matches, () => false)
}

function Sheet({ open, label, onClose, children, side }: {
  open: boolean; label: string; onClose: () => void; children: ReactNode; side: boolean
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const el = dialog.current!
    if (open) el.showModal()
    return () => el.close()
  }, [open])
  return <dialog ref={dialog} className={side ? 'nav-drawer' : 'inspector-sheet'} aria-label={label}
    onCancel={e => { e.preventDefault(); onClose() }}
    onClick={e => { if (e.target === e.currentTarget) onClose() }}>{children}</dialog>
}

export function Shell({ children, area, navigate, element, subtitle, project, message, ...shared }: Pick<Workspace,
  'area' | 'navigate' | 'modelTab' | 'setModelTab' | 'selectedBar' | 'selectBar' | 'problem'> & {
  children: ReactNode
  element?: string
  subtitle: ReactNode
  project: (compact: boolean) => ReactNode
  message: ReactNode
}) {
  const t = useT()
  const s = t.shell
  const compact = useMedia('(max-width: 760px)')
  const drawer = useMedia('(max-width: 1139px)')
  const [action, setAction] = useState<HTMLDivElement | null>(null)
  const [sidebar, setSidebar] = useState<HTMLDivElement | null>(null)
  const [toolbar, setToolbar] = useState<HTMLDivElement | null>(null)
  const [inspector, setInspector] = useState<HTMLElement | null>(null)
  const [timeline, setTimeline] = useState<HTMLDivElement | null>(null)
  const [collapsed, setCollapsed] = useState(false)
  const [navShown, setNavShown] = useState(false)
  const [panelHidden, setPanelHidden] = useState(false)
  const [sheetShown, setSheetShown] = useState(false)
  const [help, setHelp] = useState<{ area: Area; tab: Workspace['modelTab'] } | null>(null)
  const helpButton = useRef<HTMLButtonElement>(null)
  const navOpen = drawer ? navShown : !collapsed
  const inspectorOpen = compact ? sheetShown : !panelHidden
  const showNav = useRef<HTMLButtonElement>(null)
  const hideNav = useRef<HTMLButtonElement>(null)
  function setNavOpen(open: boolean) {
    if (drawer) setNavShown(open)
    else {
      setCollapsed(!open)
      requestAnimationFrame(() => (open ? hideNav : showNav).current?.focus())
    }
  }
  function setInspectorOpen(open: boolean) {
    if (compact) setSheetShown(open)
    else setPanelHidden(!open)
  }
  function visit(next: Area) {
    setNavShown(false)
    setSheetShown(false)
    navigate(next)
  }
  function closeHelp() {
    setHelp(null)
    requestAnimationFrame(() => helpButton.current?.focus())
  }
  const nav = <aside className="app-sidebar" hidden={!drawer && !navOpen}>
    <div className="app-brand">
      <img src={import.meta.env.BASE_URL + 'calcina-logo-light.svg'} alt="Calcina" />
      <button ref={hideNav} aria-label={s.hideNav} title={s.hideNav} onClick={() => setNavOpen(false)}><Icon name="sidebar" /></button>
    </div>
    <nav aria-label={t.builder.project.group}>
      <h2>{t.builder.project.group}</h2>
      {(['model', 'thermal', 'resistance', 'comparison', 'report'] as const).map(key =>
        <button key={key} aria-pressed={area === key} onClick={() => visit(key)}><Icon name={key} />{t.editor[key]}</button>)}
    </nav>
    <div className="app-context" ref={setSidebar} />
    <a className="app-scope" target="_blank" rel="noopener noreferrer" href={t.badgeHref}
      title={t.badge + ' · Calcina v' + __APP_VERSION__}>
      <Icon name="info" size={16} />{s.validation}<span className="sr-only"> · {t.badge} · Calcina v{__APP_VERSION__}</span>
    </a>
  </aside>
  const panel = <aside ref={setInspector} aria-label={t.editor[area]} className="work-inspector" hidden={!compact && !inspectorOpen} />
  const time = <div ref={setTimeline} className="work-time" />
  const inspectorLabel = inspectorOpen ? s.hideInspector : s.showInspector
  const code = element?.match(/^(?:reinforced concrete beam|beam|viga)\s+([\w-]+)$/i)?.[1]
  const title = code ? s.beam + ' ' + code : element || s.untitled
  return <Context value={{ ...shared, area, navigate: visit, compact, inspectorOpen, setInspectorOpen, setNavOpen }}>
    <Targets value={{ toolbar, sidebar, inspector, timeline, action }}>
      <div className="app-shell" data-area={area}>
        {drawer ? <Sheet side open={navOpen} label={t.builder.project.group} onClose={() => setNavOpen(false)}>{nav}</Sheet> : nav}
        <div className="app-content">
          <header className="app-toolbar">
            <div className="app-title">
              {(drawer || !navOpen) && <button className="icon-button" aria-label={s.showNav} title={s.showNav}
                ref={showNav} onClick={() => setNavOpen(true)}><Icon name="sidebar" /></button>}
              <div title={element || title}><h1>{title}</h1><p>{subtitle}</p></div>
            </div>
            <div className="app-views" ref={setToolbar} />
            <div className="app-actions">
              <div className="contents" ref={setAction} />
              <button ref={helpButton} className="icon-button app-help" aria-label={s.help} title={s.help} aria-expanded={!!help}
                onClick={() => help ? closeHelp() : setHelp({ area, tab: shared.modelTab })}><Icon name="help" size={22} /></button>
              {project(compact)}
              <button className="icon-button" aria-label={inspectorLabel} title={inspectorLabel} aria-expanded={inspectorOpen}
                onClick={() => setInspectorOpen(!inspectorOpen)}><Icon name="inspector" /></button>
            </div>
          </header>
          {message}
          <div className="work-area">
            <div className="work-main">
              <main>{children}</main>
              {(!compact || !inspectorOpen) && time}
            </div>
            {compact ? <Sheet side={false} open={inspectorOpen} label={t.editor[area]} onClose={() => setInspectorOpen(false)}>
              <div className="sheet-heading"><div><strong>{t.editor[area]}</strong><p>{element || title}</p></div>
                <button className="icon-button" aria-label={s.hideInspector} onClick={() => setInspectorOpen(false)}><Icon name="close" /></button>
              </div>
              {panel}
              {inspectorOpen && time}
            </Sheet> : panel}
          </div>
        </div>
      </div>
      {help && <Suspense fallback={null}><HelpWindow at={help} compact={compact} onClose={closeHelp} /></Suspense>}
    </Targets>
  </Context>
}
