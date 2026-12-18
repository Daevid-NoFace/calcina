import { useContext } from 'react'
import { LangContext } from './context'
import { en } from './en'
import { es } from './es'

const dicts = { es, en }

/** Active dictionary. */
export function useT(): typeof es {
  return dicts[useLang().lang]
}

/** Active language and its setter. */
export function useLang() {
  return useContext(LangContext)
}
