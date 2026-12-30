const paths = {
  pointer: 'M5 3l15 10-7 1-4 7z',
  hand: 'M7 12V6a1.6 1.6 0 013.2 0v5-7a1.6 1.6 0 013.2 0v7-6a1.6 1.6 0 013.2 0v7-4a1.6 1.6 0 013.2 0v7c0 4-2 7-7 7-3 0-5-2-6-4l-3.5-6c-1-2 1-3 2.5-1.6L7 12',
  minus: 'M4 12h16',
  fit: 'M3 9V4h5m8 0h5v5M3 15v5h5m8 0h5v-5M8 9h8v6H8z',
  model: 'M12 2 3 7v10l9 5 9-5V7z M3 7l9 5 9-5M12 12v10',
  thermal: 'M9 2c1 6 6 6 4 11-2 0-3-1-4-3-2 2-4 4-4 6a7 7 0 0 0 14-1c0-5-5-10-10-13Z',
  resistance: 'M3 3v18h18M6 14l5-6 4 4 6-7',
  comparison: 'M3 4h18v16H3z M12 4v16 M6 8h3 M15 8h3 M6 12h3 M15 12h3',
  report: 'M5 2h10l4 4v16H5z M14 2v5h5M8 11h8m-8 4h8m-8 4h5',
  sidebar: 'M4 3h16q1 0 1 2v14q0 2-2 2H5q-2 0-2-2V5q0-2 1-2ZM9 3v18',
  inspector: 'M4 3h16q1 0 1 2v14q0 2-2 2H5q-2 0-2-2V5q0-2 1-2ZM15 3v18',
  folder: 'M3 18V5h6l2 2h9v4M3 19l3-8h16l-3 8z',
  save: 'M12 3v12m-5-5 5 5 5-5M4 15v5h16v-5',
  link: 'M9 15l6-6m-2-3 2-2a4 4 0 0 1 6 6l-4 4m-6 4-2 2a4 4 0 0 1-6-6l4-4',
  more: 'M5 12h.2m6.8 0h.2m6.8 0h.2',
  info: 'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0M12 16v-5m0-4v.5',
  warning: 'M10.4 4a1.8 1.8 0 0 1 3.2 0l8 14a1.8 1.8 0 0 1-1.6 2.7H4A1.8 1.8 0 0 1 2.4 18zM12 9v4m0 3v.4',
  close: 'M6 6l12 12M6 18 18 6', right: 'M9 5l7 7-7 7', down: 'M5 9l7 7 7-7',
  check: 'M4 12l5 5L20 6', plus: 'M4 12h16M12 4v16', back: 'M20 12H4m7-7-7 7 7 7',
  next: 'M20 5v14M5 5l11 7-11 7z', previous: 'M4 5v14M19 5 8 12l11 7z',
  play: 'M5 3l15 9-15 9z', pause: 'M7 4v16M17 4v16',
  overview: 'M2 3h20v18H2zM2 9h20M9 9v12', section: 'M6 2h12v20H6z',
  layers: 'M2 7l10-5 10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5',
  expand: 'M14 3h7v7M21 3l-7 7M10 21H3v-7m0 7 7-7',
  print: 'M6 9V3h12v6M6 17H2V9h20v8h-4M6 14h12v7H6z',
  help: 'M8.5 8.5a3.5 3.5 0 1 1 5 3.2q-1.5.8-1.5 2.3v1M12 19.5v.1',
  book: 'M5 4.5Q5 2 7.5 2H20v14H7.5Q5 16 5 18.5ZM5 18.5Q5 16 7.5 16H20v5H7.5Q5 21 5 18.5Z',
  bookOpen: 'M12 6C9 3.5 5 3.5 1.5 4.5v14C5 17.5 9 17.5 12 20c3-2.5 7-2.5 10.5-1.5v-14C19 3.5 15 3.5 12 6ZM12 6v14',
  topic: 'M5 2h9.5L19 6.5V22H5zM9.7 10.2a2.3 2.3 0 1 1 3.3 2q-1 .6-1 1.6M12 17.1v.1',
  goto: 'M10 4H4v16h16v-6M14 3h7v7M21 3 11 13',
  copy: 'M8 8h13v13H8zM15 5V3H3v12h2', trash: 'M3 6h18M9 6V3h6v3M5 6l2 15h10l2-15M10 10v7m4-7v7',
}

export type IconName = keyof typeof paths

export function Icon({ name, size = 18 }: { name: IconName; size?: number }) {
  return <svg aria-hidden="true" width={size} height={size} viewBox="0 0 24 24" fill="none"
    stroke="currentColor" strokeWidth={name === 'more' || name === 'pause' ? 3.5 : 1.7}
    strokeLinecap="round" strokeLinejoin="round"><path d={paths[name]} /></svg>
}
