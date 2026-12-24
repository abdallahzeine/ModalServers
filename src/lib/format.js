export const gb = (bytes) => (bytes >= 99.95e9 ? (bytes / 1e9).toFixed(0) : (bytes / 1e9).toFixed(1)) + ' GB'

export const compact = (n) => Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 }).format(n)

/** Token counts are powers of two: 32768 is "32K". */
export const tokens = (n) =>
  n >= 1048576 ? `${+(n / 1048576).toFixed(1)}M` : n >= 1024 ? `${+(n / 1024).toFixed(1)}K` : String(n)

/** An estimate, so no more than two digits that matter. */
export const speed = (n) => (n < 10 ? n.toFixed(1) : String(+n.toPrecision(2)))

export function ago(date) {
  const seconds = (Date.now() - new Date(date)) / 1000
  if (!(seconds >= 0)) return ''
  for (const [unit, size] of [['year', 31536e3], ['month', 2592e3], ['day', 86400], ['hour', 3600], ['minute', 60]]) {
    const n = Math.floor(seconds / size)
    if (n) return `${n} ${unit}${n > 1 ? 's' : ''} ago`
  }
  return 'just now'
}

export const clock = (seconds) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, '0')}`

/** Quoted for a POSIX shell. */
export const shell = (args) =>
  args.map((a) => (/^[\w@%+=:,./-]+$/.test(a) ? a : `'${a.replaceAll("'", `'\\''`)}'`)).join(' ')
