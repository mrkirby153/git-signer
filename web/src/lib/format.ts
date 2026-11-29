const relative = new Intl.RelativeTimeFormat(undefined, { numeric: 'auto', style: 'short' })
const absolute = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'medium' })
const count = new Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 })

const units: [Intl.RelativeTimeFormatUnit, number][] = [
  ['year', 31_536_000],
  ['month', 2_592_000],
  ['week', 604_800],
  ['day', 86_400],
  ['hour', 3_600],
  ['minute', 60],
]

export function timeAgo(unixSeconds: number, now = Date.now() / 1000): string {
  const delta = unixSeconds - now
  if (Math.abs(delta) < 45) return 'just now'
  for (const [unit, seconds] of units) {
    if (Math.abs(delta) >= seconds) return relative.format(Math.round(delta / seconds), unit)
  }
  return relative.format(Math.round(delta / 60), 'minute')
}

export function formatTime(unixSeconds: number): string {
  return absolute.format(unixSeconds * 1000)
}

export function formatCount(value: number): string {
  return value < 10_000 ? value.toLocaleString() : count.format(value)
}

/** Groups a fingerprint in blocks of four, as gpg prints it. */
export function formatFingerprint(fingerprint: string): string {
  return fingerprint.match(/.{1,4}/g)?.join(' ') ?? fingerprint
}

export function shortId(id: string, length = 10): string {
  return id.slice(0, length)
}

export function shortNode(node: string): string {
  return node.replace(/\.$/, '').split('.')[0] ?? node
}
