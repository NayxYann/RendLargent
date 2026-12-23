<script lang="ts">
  import { onMount } from 'svelte'
  import { inApp, native } from './lib/api'
  import type { TabId } from './lib/types'
  import { app, arrive, ask, checkUpdate, dismiss, guard, hidden, installUpdate, reload, replay, send, show } from './lib/state.svelte'
  import { collect, here, isMain, on, onChanged, onShow } from './lib/windows'
  import { colorOf } from './lib/people'
  import Dialogs from './parts/Dialogs.svelte'
  import Icon from './parts/Icon.svelte'
  import SaveState from './parts/SaveState.svelte'
  import Tabs, { type Tab } from './parts/Tabs.svelte'
  import Accueil from './pages/Accueil.svelte'
  import Couple from './pages/Couple.svelte'
  import Ensemble from './pages/Ensemble.svelte'
  import Epargne from './pages/Epargne.svelte'
  import Perso from './pages/Perso.svelte'
  import Recherche from './pages/Recherche.svelte'
  import Reglages from './pages/Reglages.svelte'
  import Session from './pages/Session.svelte'
  import SessionMenu from './parts/SessionMenu.svelte'
  import Secours from './pages/Secours.svelte'

  const s = $derived(app.boot?.settings)
  const all: Record<TabId, Tab> = {
    couple: { id: 'couple', label: 'Budget couple', icon: 'two', color: 'couple' },
    perso: { id: 'perso', label: 'Budget personnel', icon: 'person', color: 'perso' },
    ensemble: { id: 'ensemble', label: "Vue d'ensemble", icon: 'view', color: 'ensemble' },
    epargne: { id: 'epargne', label: 'Épargne', icon: 'savings', color: 'epargne' },
  }
  const enabled = (t: TabId) => (t !== 'ensemble' || s?.overview) && (t !== 'epargne' || s?.savings)
  /** Onglets de cette fenêtre, dans l'ordre choisi. */
  const tabs = $derived.by(() => {
    const l = app.boot?.layout
    if (!l) return []
    const list = isMain ? l.tabs.filter((t) => !Object.values(l.windows).flat().includes(t)) : (l.windows[here] ?? [])
    return list.filter(enabled).map((t) => all[t])
  })
  // L'onglet affiché part ailleurs : son voisin prend la place. Celui qui arrive se montre.
  $effect(() => {
    const has = (p: string | null) => tabs.some((t) => t.id === p)
    if (app.awaited && has(app.awaited)) { app.page = app.awaited; app.awaited = null }
    else if (tabs.length && app.page in all && !has(app.page)) app.page = tabs[0].id
  })
  // Pages désactivées dans les réglages : pas de fenêtre vide, et toujours un onglet
  // dans la principale.
  $effect(() => {
    if (tabs.length || !app.boot || !app.view) return
    const l = $state.snapshot(app.boot.layout)
    if (isMain) guard(async () => { for (const slot of Object.keys(l.windows)) await collect(slot); await reload() })
    else if (l.windows[here]) guard(() => collect())
    else if (!inApp) window.close()
  })
  const accent = $derived(tabs.find((t) => t.id === app.page)?.color ?? 'neutre')

  let systemDark = $state(matchMedia('(prefers-color-scheme: dark)').matches)
  $effect(() => {
    const dark = s?.theme === 'sombre' || (s?.theme !== 'clair' && systemDark)
    const root = document.documentElement
    root.dataset.theme = dark ? 'sombre' : 'clair'
    for (const p of app.boot?.people ?? []) {
      const c = colorOf(p.color)[dark ? 'sombre' : 'clair']
      root.style.setProperty(`--p${p.id}`, c.main)
      root.style.setProperty(`--on-p${p.id}`, c.on)
      // L'onglet et le bandeau du budget personnel prennent la couleur de la personne.
      if (p.id === app.who) {
        root.style.setProperty('--perso', c.band)
        root.style.setProperty('--perso-soft', c.soft)
      }
    }
  })

  let view = $state<HTMLElement>()
  $effect(() => { void app.page; void app.charts; void app.section; view?.scrollTo(0, 0) })

  onMount(() => {
    const mq = matchMedia('(prefers-color-scheme: dark)')
    const onTheme = (e: MediaQueryListEvent) => (systemDark = e.matches)
    mq.addEventListener('change', onTheme)
    reload()
      .then(() => {
        if (inApp) native('ready')
        if (!isMain) return
        if (app.boot?.settings?.autoUpdate && app.boot.settings.ready) checkUpdate()
      })
      .catch((e) => (app.fatal = String(e?.message ?? e)))
    // Fenêtre restée ouverte plusieurs jours : le nouveau mois se prépare au retour.
    const onFocus = () => { if (app.boot && !app.boot.broken && !app.modal) guard(reload) }
    window.addEventListener('focus', onFocus)
    const offs = [
      on<number>('update-progress', (p) => (app.update.progress = p)),
      // Saisies arrivées de l'autre ordinateur, ou faites dans une autre fenêtre.
      on('shared', () => guard(reload)),
      onChanged(() => guard(reload)),
      onShow(arrive),
      on<string>('close-blocked', (why) => {
        if (!isMain) return
        ask("Vos dernières modifications n'ont pas été envoyées", `${why}\n\nElles sont bien enregistrées sur cet ordinateur et partiront au prochain démarrage. L'autre ordinateur ne les verra pas d'ici là.`, [
          { label: 'Réessayer', look: 'main', run: () => native('close_app', { force: false }) },
          { label: 'Fermer quand même', look: 'danger', run: () => native('close_app', { force: true }) },
        ])
      }),
    ]
    return () => {
      mq.removeEventListener('change', onTheme)
      window.removeEventListener('focus', onFocus)
      offs.forEach((f) => f())
    }
  })

  function keys(e: KeyboardEvent) {
    if (!e.ctrlKey || e.altKey || app.modal || !s?.ready) return
    const k = e.key.toLowerCase()
    if (k === 'z' || k === 'y') {
      // Dans un champ, ces touches corrigent la frappe, comme partout.
      if ((e.target as Element).closest('input:not([type=checkbox])')) return
      e.preventDefault()
      return void replay(k === 'y' || e.shiftKey ? 'redo' : 'undo')
    }
    const tab = tabs[+k - 1]
    if (tab) { e.preventDefault(); app.page = tab.id }
    else if (k === 's') { e.preventDefault(); send() }
    else if (k === 'f') { e.preventDefault(); show('recherche') }
    else if (k === 'n' && app.view?.exists && !app.view.closed) {
      e.preventDefault()
      const perso = app.page === 'perso'
      if (perso && hidden(app.who)) return
      app.modal = { type: 'op', kind: perso ? 'personnelle' : 'commune', month: app.month, person: perso ? app.who : app.boot!.session! }
    }
  }
</script>

<svelte:window onkeydown={keys} oncontextmenu={(e) => { if (!(e.target as Element).closest('input')) e.preventDefault() }} />

{#if app.fatal}
  <div class="empty"><h2>RendLargent n'a pas pu démarrer</h2><p>{app.fatal}</p></div>
{:else if !isMain && app.boot && (app.boot.broken || app.boot.session === null || !s?.ready)}
  <div class="closed"><Icon name="lock" size={30} /><p>Session fermée. Ouvrez-la dans la fenêtre principale.</p></div>
{:else if app.boot?.broken}
  <Secours />
{:else if app.boot?.session === null}
  <Session />
{:else if app.boot && !s?.ready}
  <Accueil />
{:else if app.boot && app.view && tabs.length}
  <div class="shell" style:--accent="var(--{accent})">
    <nav aria-label="Onglets">
      {#if isMain}<button type="button" class="brand" title="Ouvrir la page du projet sur GitHub" onclick={() => guard(() => native('open_project'))}>RendLargent</button>{/if}
      <Tabs {tabs} {all} />
      <span class="grow"></span>
      {#if isMain && app.update.status === 'disponible'}<button type="button" class="btn small" onclick={installUpdate}>Mettre à jour vers {app.update.version}</button>
      {:else if app.update.status === 'telechargement'}<span class="small muted">Mise à jour : {Math.round(app.update.progress * 100)} %</span>{/if}
      {#if isMain && app.boot.share?.conflicts.length}<button type="button" class="btn small" onclick={() => (app.modal = { type: 'conflicts' })}><Icon name="alert" size={16} />À vérifier : {app.boot.share.conflicts.length}</button>{/if}
      {#if app.boot.share?.error}<button type="button" class="tool alert" title="Partage : {app.boot.share.error}" aria-label="Problème de partage" onclick={() => show('reglages', { section: 'partage' })}><Icon name="alert" size={20} /></button>{/if}
      <SaveState />
      <button type="button" class="tool" disabled={!app.boot.undo} title={app.boot.undo ? `Annuler : ${app.boot.undo} (Ctrl + Z)` : 'Rien à annuler'} aria-label="Annuler la dernière action" onclick={() => replay('undo')}><Icon name="undo" size={20} /></button>
      <button type="button" class="tool" disabled={!app.boot.redo} title={app.boot.redo ? `Rétablir : ${app.boot.redo} (Ctrl + Y)` : 'Rien à rétablir'} aria-label="Rétablir l'action annulée" onclick={() => replay('redo')}><Icon name="redo" size={20} /></button>
      {#if isMain}
      <span class="sep"></span>
      <button type="button" class="tool" aria-current={app.page === 'recherche' ? 'page' : undefined} title="Rechercher (Ctrl + F)" aria-label="Rechercher" onclick={() => (app.page = 'recherche')}><Icon name="search" size={20} /></button>
      <button type="button" class="tool" aria-current={app.page === 'reglages' ? 'page' : undefined} title="Réglages" aria-label="Réglages" onclick={() => (app.page = 'reglages')}><Icon name="settings" size={20} /></button>
      <SessionMenu />
      {/if}
    </nav>
    <div class="view" bind:this={view}>
      {#if app.page === 'couple'}<Couple />
      {:else if app.page === 'perso'}<Perso />
      {:else if app.page === 'ensemble'}<Ensemble />
      {:else if app.page === 'epargne'}<Epargne />
      {:else if app.page === 'recherche'}<Recherche />
      {:else}<Reglages />{/if}
    </div>
  </div>
{/if}

<Dialogs />

<div class="toasts" role="status">
  {#each app.toasts as t (t.id)}
    <div class={['toast', { bad: t.bad }]}>
      <span class="grow">{t.text}</span>
      {#if t.undo}<button type="button" class="link" onclick={() => { dismiss(t.id); replay('undo') }}>Annuler</button>{/if}
      <button type="button" class="x" aria-label="Fermer" onclick={() => dismiss(t.id)}><Icon name="close" size={16} /></button>
    </div>
  {/each}
</div>

<style>
  .shell { height: 100%; display: grid; grid-template: auto minmax(0, 1fr) / minmax(0, 1fr); }
  nav { display: flex; align-items: flex-end; gap: 6px; padding: 10px 18px 0; background: var(--card); }
  .closed { height: 100%; display: grid; place-content: center; justify-items: center; gap: 14px; background: var(--couple); color: #fff; }
  .brand { align-self: center; border: 0; background: none; padding: 4px 12px 12px 10px; font-family: var(--display); font-weight: 750; font-size: 18px; letter-spacing: -0.02em; }
  .tool { display: grid; place-items: center; width: 40px; height: 40px; margin-bottom: 6px; border: 0; border-radius: 11px; background: none; color: var(--ink2); }
  .tool.alert { color: var(--warn); }
  .tool:disabled { opacity: 0.35; }
  .sep { align-self: center; width: 1px; height: 22px; margin-bottom: 6px; background: var(--line); }
  .tool:hover:not(:disabled), .tool[aria-current] { background: var(--soft); color: var(--ink); }
  nav .btn { margin-bottom: 9px; }
  .brand:hover { text-decoration: underline; text-underline-offset: 4px; }
  .tool, nav .btn { flex: none; }
  @media (max-width: 1180px) { .brand { display: none; } }
  @media (max-width: 1060px) { nav { padding: 10px 10px 0; gap: 3px; } .tool { width: 34px; } }
  .view { overflow: auto; }
  .view :global(main) { display: grid; gap: 18px; max-width: 1360px; margin: 0 auto; padding: 20px 28px 40px; }
  .toasts { position: fixed; left: 50%; bottom: 22px; transform: translateX(-50%); z-index: 50; display: grid; gap: 8px; width: min(520px, calc(100vw - 40px)); pointer-events: none; }
  .toast { display: flex; align-items: center; gap: 14px; padding: 12px 12px 12px 18px; border-radius: 13px; background: #1b2133; color: #fff; box-shadow: 0 16px 40px -14px rgb(0 0 0 / 0.6); pointer-events: none; }
  .toast button { pointer-events: auto; }
  .toast.bad { background: #9d231b; }
  .x { display: grid; place-items: center; width: 28px; height: 28px; border: 0; border-radius: 7px; background: none; color: inherit; opacity: 0.8; }
  .x:hover { opacity: 1; background: rgb(255 255 255 / 0.15); }
</style>
