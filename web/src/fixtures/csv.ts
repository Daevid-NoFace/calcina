/** Rows of a Calcina CLI CSV (comment lines and header skipped) as numbers. */
export function parseCliCsv(text: string): { time: number; x: number; y: number; t: number }[] {
  return text
    .split('\n')
    .filter((l) => l.trim() !== '' && !l.startsWith('#') && !l.startsWith('time_min'))
    .map((l) => {
      const [time, x, y, t] = l.split(',').map(Number)
      return { time, x, y, t }
    })
}
