import { useEffect, useState, type ReactNode } from 'react'
import { LangContext, type Lang } from './context'
import { useLang } from './hooks'

const KEY = 'calcina.lang'

function initialLang(): Lang {
  const saved = localStorage.getItem(KEY)
  if (saved === 'es' || saved === 'en') return saved
  return navigator.language.toLowerCase().startsWith('es') ? 'es' : 'en'
}

export function LangProvider({ children }: { children: ReactNode }) {
  const [lang, setLang] = useState<Lang>(initialLang)
  useEffect(() => {
    document.documentElement.lang = lang
    localStorage.setItem(KEY, lang)
  }, [lang])
  return <LangContext value={{ lang, setLang }}>{children}</LangContext>
}

/** Local dictionary for the document without changing the app preference. */
export function DocumentLanguage({ lang, children }: { lang: Lang; children: ReactNode }) {
  const { setLang } = useLang()
  return <LangContext value={{ lang, setLang }}>{children}</LangContext>
}
