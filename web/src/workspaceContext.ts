import { createContext, useContext } from 'react'
import type { Bar, MechanicalFields } from './reinforcement'

export type Area = 'model' | 'thermal' | 'resistance' | 'comparison' | 'report'
export type ModelTab = 'section' | 'fire' | keyof MechanicalFields
export type Workspace = {
  area: Area
  navigate: (area: Area) => void
  compact: boolean
  inspectorOpen: boolean
  setInspectorOpen: (open: boolean) => void
  setNavOpen: (open: boolean) => void
  modelTab: ModelTab
  setModelTab: (tab: ModelTab) => void
  selectedBar?: Bar
  selectBar: (bar?: Bar) => void
  problem: string | null
}
export const Context = createContext<Workspace>({
  area: 'model', navigate() {}, compact: false, inspectorOpen: true, setInspectorOpen() {}, setNavOpen() {},
  modelTab: 'reinforcement', setModelTab() {}, selectBar() {}, problem: null,
})
export const useWorkspace = () => useContext(Context)
