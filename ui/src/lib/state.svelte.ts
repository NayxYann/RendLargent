import { api, ApiError, native, inApp } from './api'
import { announce, here, placeOf, showElsewhere, type Go } from './windows'
import type { Boot, Category, CategoryKind, Goal, HistoryRow, Kind, MonthView, Op, TabId, UpdateState } from './types'

export type Page = TabId | 'recherche' | 'reglages'
export type Section = 'profils' | 'affichage' | 'categories' | 'partage' | 'donnees' | 'versions' | 'raccourcis' | 'effacer'

export interface Action {
  label: string
  run?: () => unknown
  look?: 'main' | 'danger' | 'plain'
}
export type ModalState =
  | { type: 'op'; op?: Op; kind: Kind; month: string; person: number }
  | { type: 'transfer' }
  | { type: 'goal'; goal?: Goal }
  | { type: 'saving'; goal: Goal; withdraw: boolean }
  | { type: 'conflicts' }
  | { type: 'reset' }
  | { type: 'confirm'; title: string; text: string; actions: Action[] }

interface Toast { id: number; text: string; bad: boolean; undo: boolean }

export const app = $state({
  boot: null as Boot | null,
  month: '',
  view: null as MonthView | null,
  history: [] as HistoryRow[],
  goals: [] as Goal[],
  page: 'couple' as Page,
  /** Onglet en route vers cette fenêtre, à montrer dès qu'il arrive. */
  awaited: null as Page | null,
  /** Page ouverte dans les réglages. */
  section: 'profils' as Section,
  /** Sous-page des budgets : opérations du mois ou graphiques. */
  charts: false,
  /** Personne affichée dans le budget personnel. */
  who: 1,
  /** Vue d'ensemble : 0 pour le foyer, sinon une personne. */
  scope: 0,
  modal: null as ModalState | null,
  toasts: [] as Toast[],
  update: { status: 'inconnu', version: '', notes: '', progress: 0, message: '' } as UpdateState,
  fatal: '',
  /** Session à proposer sur l'écran « Qui êtes-vous ? ». */
  wanted: 0,
})

let ticket = 0

/** Recharge tout ce qui est affiché : les calculs viennent toujours du moteur. */
export async function reload() {
  const mine = ++ticket
  const boot = await api<Boot>('boot')
  if (boot.broken || boot.session === null) {
    if (mine === ticket) Object.assign(app, { boot, view: null, modal: null, history: [], goals: [] })
    return
  }
  const month = app.month || boot.currentMonth
  const [view, history, goals] = await Promise.all([
    api<MonthView>('month', { month }),
    api<HistoryRow[]>('history'),
    api<Goal[]>('goals'),
  ])
  if (mine !== ticket) return
  if (app.boot?.session !== boot.session) app.who = app.scope = boot.session
  if (boot.people.every((p) => !p.hidden) && !app.boot?.session) app.scope = 0
  Object.assign(app, { boot, month, view, history, goals })
}

/** Va à une page, même si elle est dans une autre fenêtre. */
export function show(page: Page, to: Go = {}) {
  const at = placeOf(page, app.boot?.layout)
  if (at === here) arrive(page, to)
  else guard(async () => showElsewhere(page, at, to))
}
export function arrive(page: Page, to: Go = {}) {
  if (placeOf(page, app.boot?.layout) === here) app.page = page
  else app.awaited = page
  if (to.section) app.section = to.section
  if (to.who) app.who = to.who
  if (to.month) {
    app.charts = false
    go(to.month)
  }
}

/** Ctrl + S : envoie au dossier partagé, s'il y en a un. */
export function send() {
  const s = app.boot?.share
  if (!s) return toast('Tout est déjà enregistré sur cet ordinateur.')
  if (!s.unsent && !s.sending) return toast('Tout est déjà dans le dossier partagé.')
  return act('share_send')
}

/** Place le curseur dans un champ qui vient d'apparaître. */
export const focus = (n: HTMLElement) => n.focus()

export async function go(month: string) {
  app.month = month
  await guard(reload)
}

let toastId = 0
export function toast(text: string, opts: { bad?: boolean; undo?: boolean } = {}) {
  const id = ++toastId
  app.toasts = [...app.toasts.filter((t) => t.text !== text).slice(-2), { id, text, bad: !!opts.bad, undo: !!opts.undo }]
  setTimeout(() => dismiss(id), opts.undo || opts.bad ? 9000 : 4000)
}
export function dismiss(id: number) {
  app.toasts = app.toasts.filter((t) => t.id !== id)
}

/** Exécute une action ; une erreur devient un message à l'écran. */
export async function guard<T>(f: () => Promise<T>): Promise<T | undefined> {
  try {
    return await f()
  } catch (e) {
    toast(e instanceof Error ? e.message : String(e), { bad: true })
  }
}

/** Écrit, puis recharge. Lève `ApiError` si la saisie est refusée. */
export async function write<T = void>(cmd: string, args: unknown = {}): Promise<T> {
  const r = await api<T>(cmd, args)
  announce('changed')
  // Une nouvelle action : « Annuler » ne désignerait plus la bonne.
  app.toasts = app.toasts.filter((t) => !t.undo)
  await reload()
  return r
}
/** Ctrl + Z et Ctrl + Y : se rend au mois concerné pour montrer l'effet. */
export const replay = (cmd: 'undo' | 'redo') =>
  guard(async () => {
    try {
      const done = await write<{ label: string; month: string | null } | null>(cmd)
      if (!done) return
      if (done.month && done.month !== app.month) await go(done.month)
      toast(`${cmd === 'undo' ? 'Annulé' : 'Rétabli'} : ${done.label}.`)
    } catch (e) {
      await reload()
      throw e
    }
  })

export const act = (cmd: string, args: unknown = {}, done = '') =>
  guard(async () => {
    await write(cmd, args)
    if (done) toast(done)
  })

export const fieldsOf = (e: unknown): Record<string, string> => {
  if (e instanceof ApiError && Object.keys(e.fields).length) return e.fields
  return { _: e instanceof Error ? e.message : String(e) }
}

export const name = (p: number) => app.boot?.people[p - 1]?.name ?? ''
export const isMe = (p: number) => app.boot?.session === p
export const hidden = (p: number) => !!app.boot?.people[p - 1]?.hidden

/** Boîte de dialogue « choisir un dossier ». */
export async function pickFolder() {
  const ok = await (inApp ? native<boolean>('pick_folder') : api<boolean>('pick_folder'))
  return ok ? api<{ folder: string; exists: boolean }>('share_folder') : null
}

export const category = (id: number): Category | undefined => app.boot?.categories.find((c) => c.id === id)
export const categoriesOf = (kind: CategoryKind, keep = 0) =>
  (app.boot?.categories ?? []).filter((c) => c.kind === kind && (!c.archived || c.id === keep))
export const familyOf = (k: Kind): CategoryKind => (k === 'revenu_perso' ? 'revenu' : k)

export function ask(title: string, text: string, actions: Action[]) {
  app.modal = { type: 'confirm', title, text, actions }
}

export function removeOp(op: Op) {
  const run = (mode: 'seul' | 'suite') =>
    guard(async () => {
      await write('op_delete', { id: op.id, mode })
      toast(`« ${op.name} » supprimé.`, { undo: true })
    })
  if (!op.recurring) return void run('seul')
  ask(`Supprimer « ${op.name} » ?`, 'Cette opération revient chaque mois. Les autres mois déjà enregistrés ne changent pas.', [
    { label: 'Seulement ce mois-ci', look: 'main', run: () => run('seul') },
    { label: 'Ce mois-ci et les suivants', look: 'danger', run: () => run('suite') },
  ])
}

export async function saveSettings(patch: Partial<Boot['settings']>) {
  if (!app.boot) return
  await write('settings', { ...$state.snapshot(app.boot.settings), ...patch })
}

export async function checkUpdate() {
  if (!inApp) return
  app.update = { ...app.update, status: 'recherche', message: '' }
  try {
    app.update = await native<UpdateState>('update_check')
  } catch (e) {
    app.update = { ...app.update, status: 'erreur', message: e instanceof Error ? e.message : String(e) }
  }
}
export async function installUpdate() {
  app.update = { ...app.update, status: 'telechargement', progress: 0 }
  try {
    await native('update_install')
  } catch (e) {
    app.update = { ...app.update, status: 'erreur', message: e instanceof Error ? e.message : String(e) }
  }
}
