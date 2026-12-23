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
export interface Person {
  id: number
  name: string
  color: string
  private: boolean
  protected: boolean
  /** Budget personnel non consultable dans cette session. */
  hidden: boolean
}
/** Une ligne du budget, telle qu'enregistrée (0 / 1 pour vrai et faux). */
type Row = { name?: string; amount?: number; person?: number; date?: string; kind?: string; deleted?: number }
export interface Conflict { id: string; table: string; mine: boolean; person: number; kept: Row; lost: Row }
export interface Share {
  folder: string
  code: string
  person: number
  name: string
  last: string
  /** Des modifications d'ici ne sont pas encore dans le dossier. */
  unsent: boolean
  sending: boolean
  sentAt: string
  error: string
  warning: string
  peers: { device: string; name: string; person: number; news: string }[]
  conflicts: Conflict[]
}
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
export type TabId = 'couple' | 'perso' | 'ensemble' | 'epargne'

export interface Boot {
  version: string
  today: string
  currentMonth: string
  settings: Settings
  people: Person[]
  /** Personne connectée ; null : session fermée. */
  session: number | null
  share: Share | null
  /** Ordre des onglets ; `windows` : ceux des fenêtres détachées (« 1 » à « 3 »). */
  layout: { tabs: TabId[]; windows: Record<string, TabId[]> }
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
