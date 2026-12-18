import { createContext, useContext, useEffect, useState, type ReactNode } from 'react'
import { en } from './en'
import { es } from './es'

export type Lang = 'es' | 'en'
const dicts = { es, en }
const KEY = 'calcina.lang'

function initialLang(): Lang {
  const saved = localStorage.getItem(KEY)
  if (saved === 'es' || saved === 'en') return saved
  return navigator.language.toLowerCase().startsWith('es') ? 'es' : 'en'
}

const LangContext = createContext<{ lang: Lang; setLang: (l: Lang) => void }>({
  lang: 'es',
  setLang: () => {},
})

export function LangProvider({ children }: { children: ReactNode }) {
  const [lang, setLang] = useState<Lang>(initialLang)
  useEffect(() => {
    document.documentElement.lang = lang
    localStorage.setItem(KEY, lang)
  }, [lang])
  return <LangContext value={{ lang, setLang }}>{children}</LangContext>
}

/** Active dictionary. */
export function useT(): typeof es {
  return dicts[useContext(LangContext).lang]
}

/** Active language and its setter. */
export function useLang() {
  return useContext(LangContext)
}

/** Local dictionary for the document without changing the app preference. */
export function DocumentLanguage({ lang, children }: { lang: Lang; children: ReactNode }) {
  const { setLang } = useLang()
  return <LangContext value={{ lang, setLang }}>{children}</LangContext>
}
