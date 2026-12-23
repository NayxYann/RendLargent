// Fenêtres : la principale, et jusqu'à trois autres qui portent les onglets
// détachés. Dans un navigateur (en développement), « #1 » est la première.
import { listen } from '@tauri-apps/api/event'
import { api, inApp, native } from './api'
import type { Page, Section } from './state.svelte'
import type { Boot, TabId } from './types'

interface Internals { metadata: { currentWindow: { label: string } } }
const internals = (window as unknown as { __TAURI_INTERNALS__?: Internals }).__TAURI_INTERNALS__
export const label = inApp ? (internals?.metadata.currentWindow.label ?? 'main') : location.hash ? `page-${location.hash.slice(1)}` : 'main'
/** Cette fenêtre : « main », ou le numéro d'une fenêtre détachée. */
export const here = label.replace(/^page-/, '')
export const isMain = here === 'main'

export interface Go { month?: string; who?: number; section?: Section }
interface Show { window: string; page: Page; go?: Go }
/** Un onglet glissé depuis une autre fenêtre ; `x` : où est la souris dans celle-ci. */
export interface Hover { window: string; page: TabId; x: number }
type Layout = Boot['layout']

const channel = !inApp && import.meta.env.DEV ? new BroadcastChannel('rendlargent') : null
/** Développement : ce que l'application Windows fait elle-même. */
export const announce = (event: string, payload: unknown = label) => channel?.postMessage({ event, payload })

export function on<T>(event: string, f: (payload: T) => void): () => void {
  if (inApp) {
    const off = listen<T>(event, (e) => f(e.payload))
    return () => void off.then((x) => x())
  }
  const g = (e: MessageEvent) => { if (e.data.event === event) f(e.data.payload) }
  channel?.addEventListener('message', g)
  return () => channel?.removeEventListener('message', g)
}
export const onChanged = (f: () => void) => on<string>('changed', (from) => { if (from !== label) f() })
export const onShow = (f: (page: Page, go?: Go) => void) => on<Show>('show', (s) => { if (s.window === label) f(s.page, s.go) })

/** La fenêtre où se trouve une page. */
export const placeOf = (page: Page, layout?: Layout) =>
  Object.entries(layout?.windows ?? {}).find(([, tabs]) => (tabs as Page[]).includes(page))?.[0] ?? 'main'
const nameOf = (slot: string) => (slot === 'main' ? 'main' : `page-${slot}`)

/** Déplace un onglet vers « main », « new » ou une fenêtre, avant `before` ou à la
 *  fin. `atMouse` : la nouvelle fenêtre s'ouvre sous la souris. */
export async function moveTab(page: TabId, to: string, before: TabId | null, atMouse = false) {
  if (inApp) return native('tab_move', { page, to, before, here: atMouse })
  const from = placeOf(page, (await api<Boot>('boot')).layout)
  const slot = await api<string>('tab_move', { page, to, before })
  if (to === 'new' && slot !== from) window.open(`/#${slot}`, nameOf(slot), 'width=1040,height=780')
  announce('changed')
  if (slot !== from) announce('show', { window: nameOf(slot), page })
}
/** Remet tous les onglets d'une fenêtre dans la principale. */
export async function collect(slot = here) {
  if (inApp) return native('tab_collect', { window: slot })
  await api('tab_collect', { to: slot })
  announce('changed')
}

/** Pendant le glissement : une autre fenêtre est-elle prête à recevoir l'onglet ? */
export const hover = (page: TabId) => (inApp ? native<boolean>('tab_hover', { page }) : Promise.resolve(false))
/** Lâché : vrai si une autre fenêtre l'a reçu. */
export const drop = (page: TabId) => (inApp ? native<boolean>('tab_drop', { page }) : Promise.resolve(false))
/** La fenêtre suit la souris (son seul onglet vient d'être lâché ailleurs). */
export const follow = () => (inApp ? native('window_here') : Promise.resolve())

export async function showElsewhere(page: Page, slot: string, go: Go) {
  if (inApp) return native('tab_show', { page, go })
  announce('show', { window: nameOf(slot), page, go })
}
