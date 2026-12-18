import { createContext } from 'react'

export type Lang = 'es' | 'en'

export const LangContext = createContext<{ lang: Lang; setLang: (lang: Lang) => void }>({
  lang: 'es',
  setLang: () => {},
})
