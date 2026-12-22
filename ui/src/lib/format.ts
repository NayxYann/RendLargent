const NB = '\u00a0'
const MONTHS = ['janvier', 'février', 'mars', 'avril', 'mai', 'juin', 'juillet', 'août', 'septembre', 'octobre', 'novembre', 'décembre']
const SHORT = ['janv.', 'févr.', 'mars', 'avr.', 'mai', 'juin', 'juil.', 'août', 'sept.', 'oct.', 'nov.', 'déc.']

const group = (n: number) => String(n).replace(/\B(?=(\d{3})+(?!\d))/g, NB)

/** Centimes → « 1 234,56 € ». */
export function euros(c: number): string {
  const a = Math.abs(c)
  return `${c < 0 ? '−' : ''}${group(Math.floor(a / 100))},${String(a % 100).padStart(2, '0')}${NB}€`
}
export const signed = (c: number) => (c > 0 ? `+${NB}${euros(c)}` : c < 0 ? `−${NB}${euros(-c)}` : euros(0))
/** Axes des graphiques : euros entiers. */
export const round = (c: number) => `${c < 0 ? '−' : ''}${group(Math.round(Math.abs(c) / 100))}${NB}€`
/** Valeur d'un champ de saisie : « 1234,56 ». */
export const input = (c: number) => `${Math.floor(c / 100)},${String(c % 100).padStart(2, '0')}`
/** Centièmes de pour cent → « 57,14 % ». */
export const percent = (p: number) => `${Math.floor(p / 100)},${String(p % 100).padStart(2, '0')}${NB}%`

export const monthName = (m: string) => `${MONTHS[+m.slice(5) - 1]} ${m.slice(0, 4)}`
export const monthOnly = (m: string) => MONTHS[+m.slice(5) - 1]
export const monthShort = (m: string) => SHORT[+m.slice(5) - 1]
export const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1)
/** « de décembre », « d'avril » */
export const ofMonth = (m: string) => (/^[ao]/.test(monthOnly(m)) ? `d'${monthOnly(m)}` : `de ${monthOnly(m)}`)

export function shift(m: string, by: number): string {
  const i = +m.slice(0, 4) * 12 + +m.slice(5) - 1 + by
  return `${Math.floor(i / 12)}-${String((i % 12) + 1).padStart(2, '0')}`
}
export const lastDay = (m: string) => `${m}-${new Date(+m.slice(0, 4), +m.slice(5), 0).getDate()}`
export const day = (d: string) => `${+d.slice(8)} ${SHORT[+d.slice(5, 7) - 1]}`
export const longDate = (d: string) => `${+d.slice(8) === 1 ? '1er' : +d.slice(8)} ${MONTHS[+d.slice(5, 7) - 1]} ${d.slice(0, 4)}`

/** « d'Alex », « de Camille » */
export const of = (name: string) => (/^[aeiouyhàâäéèêëîïôöùûü]/i.test(name) ? `d'${name}` : `de ${name}`)

export const fold = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase()
export const sum = (l: number[]) => l.reduce((a, b) => a + b, 0)
export const plural = (n: number, one: string, many: string) => `${n} ${n > 1 ? many : one}`
