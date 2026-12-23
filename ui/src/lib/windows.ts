// Fenêtres : la principale, et une par onglet détaché. Dans un navigateur (en
// développement), un onglet détaché est une fenêtre « #perso » du navigateur.
import { listen } from '@tauri-apps/api/event'
import { api, inApp, native } from './api'
import type { Page } from './state.svelte'

interface Internals { metadata: { currentWindow: { label: string } } }
const internals = (window as unknown as { __TAURI_INTERNALS__?: Internals }).__TAURI_INTERNALS__
export const label = inApp ? (internals?.metadata.currentWindow.label ?? 'main') : location.hash ? `page-${location.hash.slice(1)}` : 'main'
/** Page de cette fenêtre si c'est un onglet détaché. */
export const solo = (label.startsWith('page-') ? label.slice(5) : null) as Page | null

export interface Go { month?: string; who?: number }
interface Show { window: string; page: Page; go?: Go }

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

export interface Layout { tabs: Page[]; detached: Page[] }

export async function detach(page: Page, layout: Layout, here: boolean) {
  if (inApp) return native('tab_open', { page, here })
  await api('layout', { tabs: layout.tabs, detached: [...layout.detached, page] })
  window.open(`/#${page}`, `page-${page}`, 'width=1040,height=780')
  announce('changed')
}
export async function attach(page: Page, layout: Layout) {
  if (inApp) return native('tab_close', { page })
  await api('layout', { tabs: layout.tabs, detached: layout.detached.filter((p) => p !== page) })
  announce('changed')
  announce('show', { window: 'main', page })
  window.close()
}
/** Lâché au-dessus de la fenêtre principale, l'onglet y retourne. */
export const drop = (page: Page) => (inApp ? native<boolean>('tab_drop', { page }) : Promise.resolve(false))

export async function showElsewhere(page: Page, detached: boolean, go: Go) {
  if (inApp) return native('tab_show', { page, go })
  announce('show', { window: detached ? `page-${page}` : 'main', page, go })
}
