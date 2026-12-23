<script lang="ts">
  import { onMount } from 'svelte'
  import { listen } from '@tauri-apps/api/event'
  import { inApp, native } from './lib/api'
  import { app, checkUpdate, dismiss, guard, hidden, installUpdate, reload, replay, type Page } from './lib/state.svelte'
  import { colorOf } from './lib/people'
  import Dialogs from './parts/Dialogs.svelte'
  import Icon from './parts/Icon.svelte'
  import type { IconName } from './lib/icons'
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
  const tabs = $derived(
    ([
      { id: 'couple', label: 'Budget couple', icon: 'two', color: 'couple' },
      { id: 'perso', label: 'Budget personnel', icon: 'person', color: 'perso' },
      ...(s?.overview ? [{ id: 'ensemble', label: "Vue d'ensemble", icon: 'view', color: 'ensemble' }] : []),
      ...(s?.savings ? [{ id: 'epargne', label: 'Épargne', icon: 'savings', color: 'epargne' }] : []),
    ] as { id: Page; label: string; icon: IconName; color: string }[]),
  )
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
  $effect(() => { void app.page; void app.charts; view?.scrollTo(0, 0) })

  onMount(() => {
    const mq = matchMedia('(prefers-color-scheme: dark)')
    const onTheme = (e: MediaQueryListEvent) => (systemDark = e.matches)
    mq.addEventListener('change', onTheme)
    reload()
      .then(() => {
        if (inApp) native('ready')
        if (app.boot?.settings?.autoUpdate && app.boot.settings.ready) checkUpdate()
      })
      .catch((e) => (app.fatal = String(e?.message ?? e)))
    // Fenêtre restée ouverte plusieurs jours : le nouveau mois se prépare au retour.
    const onFocus = () => { if (app.boot && !app.boot.broken && !app.modal) guard(reload) }
    window.addEventListener('focus', onFocus)
    const off = inApp ? listen<number>('update-progress', (e) => (app.update.progress = e.payload)) : null
    // Des saisies viennent d'arriver de l'autre ordinateur.
    const offShared = inApp ? listen('shared', () => guard(reload)) : null
    return () => {
      mq.removeEventListener('change', onTheme)
      window.removeEventListener('focus', onFocus)
      off?.then((f) => f())
      offShared?.then((f) => f())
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
    else if (k === 'f') { e.preventDefault(); app.page = 'recherche' }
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
{:else if app.boot?.broken}
  <Secours />
{:else if app.boot?.session === null}
  <Session />
{:else if app.boot && !s?.ready}
  <Accueil />
{:else if app.boot && app.view}
  <div class="shell" style:--accent="var(--{accent})">
    <nav aria-label="Onglets">
      <span class="brand">RendLargent</span>
      <div class="tabs">
        {#each tabs as t, i (t.id)}
          <button type="button" class={['tab', { big: i < 2 }]} aria-current={app.page === t.id ? 'page' : undefined} style:--tab="var(--{t.color})" style:--tint="var(--{t.color}-soft)" onclick={() => (app.page = t.id)}>
            <Icon name={t.icon} />{t.label}
          </button>
        {/each}
      </div>
      <span class="grow"></span>
      {#if app.update.status === 'disponible'}<button type="button" class="btn small" onclick={installUpdate}>Mettre à jour vers {app.update.version}</button>
      {:else if app.update.status === 'telechargement'}<span class="small muted">Mise à jour : {Math.round(app.update.progress * 100)} %</span>{/if}
      {#if app.boot.share?.conflicts.length}<button type="button" class="btn small" onclick={() => (app.modal = { type: 'conflicts' })}><Icon name="alert" size={16} />À vérifier : {app.boot.share.conflicts.length}</button>{/if}
      {#if app.boot.share?.error}<button type="button" class="tool alert" title="Partage : {app.boot.share.error}" aria-label="Problème de partage" onclick={() => (app.page = 'reglages')}><Icon name="alert" size={20} /></button>{/if}
      <button type="button" class="tool" disabled={!app.boot.undo} title={app.boot.undo ? `Annuler : ${app.boot.undo} (Ctrl + Z)` : 'Rien à annuler'} aria-label="Annuler la dernière action" onclick={() => replay('undo')}><Icon name="undo" size={20} /></button>
      <button type="button" class="tool" disabled={!app.boot.redo} title={app.boot.redo ? `Rétablir : ${app.boot.redo} (Ctrl + Y)` : 'Rien à rétablir'} aria-label="Rétablir l'action annulée" onclick={() => replay('redo')}><Icon name="redo" size={20} /></button>
      <span class="sep"></span>
      <button type="button" class="tool" aria-current={app.page === 'recherche' ? 'page' : undefined} title="Rechercher (Ctrl + F)" aria-label="Rechercher" onclick={() => (app.page = 'recherche')}><Icon name="search" size={20} /></button>
      <button type="button" class="tool" aria-current={app.page === 'reglages' ? 'page' : undefined} title="Réglages" aria-label="Réglages" onclick={() => (app.page = 'reglages')}><Icon name="settings" size={20} /></button>
      <SessionMenu />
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
  .shell { height: 100%; display: grid; grid-template-rows: auto minmax(0, 1fr); }
  nav { display: flex; align-items: flex-end; gap: 6px; padding: 10px 18px 0; background: var(--card); }
  .brand { align-self: center; padding: 0 12px 8px 10px; font-family: var(--display); font-weight: 750; font-size: 18px; letter-spacing: -0.02em; }
  .tabs { display: flex; align-items: flex-end; gap: 5px; }
  .tab { display: inline-flex; align-items: center; gap: 8px; height: 40px; padding: 0 16px; border: 0; border-radius: 12px 12px 0 0; background: var(--tint); font-weight: 600; font-size: 14.5px; white-space: nowrap; }
  .tab.big { height: 46px; padding: 0 22px; font-size: 16px; font-weight: 650; }
  .tab:hover { filter: brightness(0.96); }
  .tab[aria-current] { background: var(--tab); color: #fff; filter: none; }
  .tab:focus-visible { outline-offset: -4px; }
  .tab[aria-current]:focus-visible { outline-color: #fff; }
  .tool { display: grid; place-items: center; width: 40px; height: 40px; margin-bottom: 6px; border: 0; border-radius: 11px; background: none; color: var(--ink2); }
  .tool.alert { color: var(--warn); }
  .tool:disabled { opacity: 0.35; }
  .sep { align-self: center; width: 1px; height: 22px; margin-bottom: 6px; background: var(--line); }
  .tool:hover:not(:disabled), .tool[aria-current] { background: var(--soft); color: var(--ink); }
  nav .btn { margin-bottom: 9px; }
  @media (max-width: 1060px) { .brand { display: none; } .tab { padding: 0 12px; } .tab.big { padding: 0 15px; } }
  .view { overflow: auto; }
  .view :global(main) { display: grid; gap: 18px; max-width: 1360px; margin: 0 auto; padding: 20px 28px 40px; }
  .toasts { position: fixed; left: 50%; bottom: 22px; transform: translateX(-50%); z-index: 50; display: grid; gap: 8px; width: min(520px, calc(100vw - 40px)); pointer-events: none; }
  .toast { display: flex; align-items: center; gap: 14px; padding: 12px 12px 12px 18px; border-radius: 13px; background: #1b2133; color: #fff; box-shadow: 0 16px 40px -14px rgb(0 0 0 / 0.6); pointer-events: none; }
  .toast button { pointer-events: auto; }
  .toast.bad { background: #9d231b; }
  .x { display: grid; place-items: center; width: 28px; height: 28px; border: 0; border-radius: 7px; background: none; color: inherit; opacity: 0.8; }
  .x:hover { opacity: 1; background: rgb(255 255 255 / 0.15); }
</style>
