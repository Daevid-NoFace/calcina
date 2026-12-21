import { useLang } from './i18n'

const es = {
  shape: { rect: 'Viga rectangular', tee: 'Viga en T', i_beam: 'Viga en I', slab: 'Losa' },
  width: 'Ancho', height: 'Canto', duration: 'Duración del incendio', exposure: 'Exposición',
  brush: 'Elige una condición y pulsa una arista.', edges: 'Exposición por arista', nodes: 'Nodos',
  mesh: 'Malla', compact: 'Reducir sección', fireActions: 'Acciones de incendio', editActions: 'Editar acciones',
  edit: 'Editar', moment: 'Momento', shear: 'Cortante', thermal: 'Ver análisis térmico', thermalShort: 'Ver térmico',
  sectionEmpty: 'Sección sin armadura', empty: 'Ya puedes consultar el análisis térmico. Para comprobar la resistencia, añade una fila o carga el ejemplo.',
  emptyShort: 'Sin armadura · Solo análisis térmico', load: 'Cargar ejemplo', faceRow: 'Cara y fila',
  count: 'Barras', axis: 'Eje a', axisHint: 'La distancia a se mide desde la cara y los laterales hasta el eje de cada barra.',
  area: 'Área de acero', editRows: 'Editar filas', editStirrups: 'Editar estribos', rowMenu: 'Opciones de fila',
  spacing: 'Separación', cover: 'Recubrimiento libre', concrete: 'Hormigón', steel: 'Acero de armadura',
  fck: 'Resistencia característica fck', fyk: 'Límite elástico característico fyk',
  noAction: 'Deja el campo en blanco si no hay acción aplicada.', apply: 'Aplicar reducción',
  draft: 'Borrador', saveDraft: 'Guardar borrador', last: 'Última fila válida', go: 'Ir al campo',
  restore: 'Restaurar fila', restoreCount: 'Volver a {n} barras',
  draftHelp: 'La geometría sigue siendo válida. Corrige el borrador para comprobar la resistencia y compartir el enlace.',
}
const en: typeof es = {
  shape: { rect: 'Rectangular beam', tee: 'T beam', i_beam: 'I beam', slab: 'Slab' },
  width: 'Width', height: 'Depth', duration: 'Fire duration', exposure: 'Exposure',
  brush: 'Select a condition, then an edge.', edges: 'Exposure by edge', nodes: 'Nodes',
  mesh: 'Mesh', compact: 'Reduce section', fireActions: 'Fire actions', editActions: 'Edit actions',
  edit: 'Edit', moment: 'Moment', shear: 'Shear', thermal: 'View thermal analysis', thermalShort: 'View thermal',
  sectionEmpty: 'Unreinforced section', empty: 'Thermal analysis is available. To check resistance, add a row or load the example.',
  emptyShort: 'Unreinforced · Thermal analysis only', load: 'Load example', faceRow: 'Face and row',
  count: 'Bar count', axis: 'Axis a', axisHint: 'The distance a runs from the face and sides to the centre of each bar.',
  area: 'Steel area', editRows: 'Edit rows', editStirrups: 'Edit stirrups', rowMenu: 'Row options',
  spacing: 'Spacing', cover: 'Clear cover', concrete: 'Concrete', steel: 'Reinforcing steel',
  fck: 'Characteristic compressive strength fck', fyk: 'Characteristic yield strength fyk',
  noAction: 'Leave a field blank if no action is applied.', apply: 'Apply reduction',
  draft: 'Draft', saveDraft: 'Save draft', last: 'Last valid row', go: 'Go to field',
  restore: 'Restore row', restoreCount: 'Restore {n} bars',
  draftHelp: 'The geometry is valid. Correct the draft to check resistance and share a link.',
}

export function useModelText() {
  const { lang } = useLang()
  return lang === 'es' ? es : en
}
