// Reflet de crates/rendlargent-core/src/model.rs. Montants en centimes.
export type Kind = 'revenu' | 'revenu_perso' | 'commune' | 'personnelle'
export type CategoryKind = 'revenu' | 'commune' | 'personnelle'
export type Pair = [number, number]

export interface Settings {
  me: number
  overview: boolean
  savings: boolean
  theme: 'systeme' | 'clair' | 'sombre'
  autoUpdate: boolean
  ready: boolean
}
export interface Person { id: number; name: string; color: string }
export interface Category {
  id: number
  kind: CategoryKind
  name: string
  color: number
  counted: boolean
  archived: boolean
  used: boolean
}
export interface Op {
  id: number
  month: string
  kind: Kind
  categoryId: number
  name: string
  amount: number
  date: string
  person: number
  recurring: boolean
  inPersonal: boolean
  note: string
}
export interface Transfer { id: number; month: string; from: number; amount: number; date: string }
export interface Saving { id: number; goalId: number; month: string; person: number; amount: number; date: string }
export interface Missing { seriesId: number; kind: Kind; name: string; amount: number; person: number }
export interface Couple {
  income: Pair
  counted: Pair
  total: number
  percent: Pair
  provisional: boolean
  share: Pair
  paid: Pair
  balance: number
  transferred: Pair
  remaining: number
}
export interface Personal {
  incomeShared: number
  incomeOwn: number
  income: number
  share: number
  expenses: number
  rest: number
  paidCommon: number
  settlement: number
  saved: number
}
export interface MonthInfo { id: string; closed: boolean }
export interface MonthView {
  month: string
  exists: boolean
  closed: boolean
  ops: Op[]
  transfers: Transfer[]
  savings: Saving[]
  counted: number[]
  couple: Couple
  personal: [Personal, Personal]
  missing: Missing[]
  due: { month: string; remaining: number }[]
}
export interface CategoryTotal { categoryId: number; person: number; amount: number }
export interface HistoryRow {
  month: string
  closed: boolean
  couple: Couple
  personal: [Personal, Personal]
  commonByCategory: CategoryTotal[]
  personalByCategory: CategoryTotal[]
}
export interface Goal {
  id: number
  name: string
  owner: number
  target: number | null
  deadline: string | null
  initial: number
  saved: number
  byPerson: Pair
  archived: boolean
  used: boolean
}
export interface Boot {
  version: string
  today: string
  currentMonth: string
  settings: Settings
  people: Person[]
  /** Prochaine action à annuler, à rétablir. */
  undo: string | null
  redo: string | null
  months: MonthInfo[]
  categories: Category[]
  broken?: string
}
export interface BackupFile { name: string; kind: 'auto' | 'avant'; date: string; size: number }
export interface UpdateState {
  status: 'inconnu' | 'recherche' | 'ajour' | 'disponible' | 'telechargement' | 'erreur'
  version: string
  notes: string
  progress: number
  message: string
}
