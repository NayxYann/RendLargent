<script lang="ts">
  // Onglets : clic pour ouvrir, glisser pour ranger, tirer hors de la barre pour
  // les mettre dans leur propre fenêtre. Clic droit : les mêmes actions.
  import type { IconName } from '../lib/icons'
  import { api } from '../lib/api'
  import { app, guard, reload, type Page } from '../lib/state.svelte'
  import { announce, attach, detach, drop, solo } from '../lib/windows'
  import Icon from './Icon.svelte'

  export interface Tab { id: Page; label: string; icon: IconName; color: string }
  let { tabs }: { tabs: Tab[] } = $props()

  const layout = $derived($state.snapshot(app.boot!.layout))
  let bar: HTMLElement
  let drag = $state<{ id: Page; dx: number; x: number; y: number; to: number; tear: boolean } | null>(null)
  let from = { x: 0, y: 0, i: -1, lefts: [] as number[], widths: [] as number[] }
  let menu = $state<{ id: Page; x: number; y: number } | null>(null)
  let moved = false

  function down(e: PointerEvent & { currentTarget: HTMLElement }, i: number) {
    menu = null
    moved = false
    if (e.button !== 0) return
    // Dès l'appui : un geste rapide sort de l'onglet avant le premier mouvement.
    e.currentTarget.setPointerCapture(e.pointerId)
    const rects = [...bar.querySelectorAll('.tab')].map((t) => t.getBoundingClientRect())
    from = { x: e.clientX, y: e.clientY, i, lefts: rects.map((r) => r.left), widths: rects.map((r) => r.width) }
  }
  function move(e: PointerEvent & { currentTarget: HTMLElement }) {
    if (from.i < 0) return
    // Bouton relâché sans qu'on l'ait su : on n'emporte rien.
    if (!e.buttons) return cancel()
    const dx = e.clientX - from.x
    const dy = e.clientY - from.y
    if (!drag) {
      if (Math.hypot(dx, dy) < 7) return
      moved = true
    }
    const middle = from.lefts[from.i] + dx + from.widths[from.i] / 2
    const to = from.lefts.filter((l, k) => k !== from.i && l + from.widths[k] / 2 < middle).length
    const outside = e.clientX < -15 || e.clientX > innerWidth + 15 || e.clientY < -15 || e.clientY > bar.getBoundingClientRect().bottom + 55
    drag = { id: tabs[from.i].id, dx, x: e.clientX, y: e.clientY, to, tear: outside && (!!solo || tabs.length > 1) }
  }
  function up() {
    const d = drag
    const i = from.i
    cancel()
    if (!d) return
    if (solo) return void (d.tear && guard(() => drop(solo!)))
    if (d.tear) return tear(d.id, true)
    if (d.to !== i) place(i, d.to)
  }
  function cancel() {
    drag = null
    from.i = -1
  }
  const tear = (id: Page, here = false) => guard(async () => {
    if (app.page === id) app.page = tabs.find((t) => t.id !== id)!.id
    await detach(id, layout, here)
    await reload()
  })
  function place(i: number, to: number) {
    const ids = tabs.map((t) => t.id)
    ids.splice(to, 0, ...ids.splice(i, 1))
    // Les onglets masqués ou détachés gardent leur place.
    const visible = new Set(ids)
    const order = layout.tabs.map((t) => (visible.has(t) ? ids.shift()! : t))
    app.boot!.layout.tabs = order as typeof layout.tabs
    guard(async () => { await api('layout', { tabs: order, detached: layout.detached }); announce('changed') })
  }
  function step(i: number, by: number) {
    menu = null
    place(i, i + by)
  }
  /** Décalage des autres onglets pendant le glissement. */
  function shift(i: number) {
    if (!drag) return 0
    if (i === from.i) return drag.dx
    if (drag.tear) return i > from.i ? -(from.widths[from.i] + 5) : 0
    if (i > from.i && i <= drag.to) return -(from.widths[from.i] + 5)
    if (i < from.i && i >= drag.to) return from.widths[from.i] + 5
    return 0
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape') { cancel(); menu = null } }} onpointerdown={(e) => { if (menu && !(e.target as Element).closest('.menu')) menu = null }} />

<div class="tabs" bind:this={bar}>
  {#each tabs as t, i (t.id)}
    <button type="button" class={['tab', { big: t.id === 'couple' || t.id === 'perso', held: drag?.id === t.id, tear: drag?.id === t.id && drag.tear }]}
      aria-current={app.page === t.id ? 'page' : undefined} style:--tab="var(--{t.color})" style:--tint="var(--{t.color}-soft)"
      style:transform={drag ? `translateX(${shift(i)}px)` : undefined}
      onpointerdown={(e) => down(e, i)} onpointermove={move} onpointerup={up} onpointercancel={cancel} onlostpointercapture={cancel}
      oncontextmenu={(e) => { e.preventDefault(); cancel(); menu = { id: t.id, x: e.clientX, y: e.clientY } }}
      onclick={() => { if (!moved) app.page = t.id }}>
      <Icon name={t.icon} /><span>{t.label}</span>
    </button>
  {/each}
  {#if solo}
    <button type="button" class="back" title="Remettre cet onglet dans la fenêtre principale" onclick={() => guard(() => attach(solo!, layout))}><Icon name="attach" size={17} />Remettre avec les autres</button>
  {/if}
</div>

{#if drag?.tear && !solo}
  <div class="ghost" style:left="{drag.x}px" style:top="{drag.y}px"><Icon name="window" size={17} />Ouvrir dans sa propre fenêtre</div>
{/if}

{#if menu}
  {const i = $derived(tabs.findIndex((t) => t.id === menu?.id))}
  <div class="menu" role="menu" style:left="{Math.min(menu.x, innerWidth - 270)}px" style:top="{menu.y}px">
    {#if solo}
      <button type="button" role="menuitem" onclick={() => guard(() => attach(solo!, layout))}>Remettre avec les autres onglets</button>
    {:else}
      <button type="button" role="menuitem" disabled={tabs.length < 2} onclick={() => { const id = menu!.id; menu = null; tear(id) }}>Ouvrir dans sa propre fenêtre</button>
      <button type="button" role="menuitem" disabled={i === 0} onclick={() => step(i, -1)}>Déplacer vers la gauche</button>
      <button type="button" role="menuitem" disabled={i === tabs.length - 1} onclick={() => step(i, 1)}>Déplacer vers la droite</button>
    {/if}
  </div>
{/if}

<style>
  .tabs { display: flex; align-items: flex-end; gap: 5px; min-width: 0; }
  /* Fenêtre étroite : les noms se raccourcissent, rien ne déborde. */
  .tab span:last-child { overflow: hidden; text-overflow: ellipsis; }
  .tab { display: inline-flex; min-width: 0; align-items: center; gap: 8px; height: 40px; padding: 0 16px; border: 0; border-radius: 12px 12px 0 0; background: var(--tint); font-weight: 600; font-size: 14.5px; white-space: nowrap; touch-action: none; }
  .tab.big { height: 46px; padding: 0 22px; font-size: 16px; font-weight: 650; }
  .tab:hover { filter: brightness(0.96); }
  .tab[aria-current] { background: var(--tab); color: #fff; filter: none; }
  .tab:focus-visible { outline-offset: -4px; }
  .tab[aria-current]:focus-visible { outline-color: #fff; }
  .tabs:has(.held) .tab:not(.held) { transition: transform 0.16s; }
  .held { position: relative; z-index: 3; cursor: grabbing; box-shadow: 0 0 22px -6px rgb(0 0 0 / 0.6); }
  .tear { opacity: 0.25; }
  .back { display: inline-flex; align-items: center; gap: 7px; height: 34px; margin: 0 0 7px 6px; padding: 0 12px; border: 1px solid var(--line); border-radius: 9px; background: none; font-weight: 600; font-size: 14px; white-space: nowrap; }
  .back:hover { background: var(--soft); }
  .ghost { position: fixed; z-index: 60; display: flex; align-items: center; gap: 8px; padding: 10px 15px; border-radius: 11px; background: #1b2133; color: #fff; font-weight: 600; font-size: 14px; transform: translate(-50%, 14px); pointer-events: none; }
  .menu { position: fixed; z-index: 60; display: grid; width: 260px; padding: 7px; border-radius: 13px; background: var(--card); border: 1px solid var(--line); box-shadow: 0 24px 60px -18px rgb(0 0 0 / 0.55); }
  .menu button { padding: 9px 11px; border: 0; border-radius: 8px; background: none; text-align: left; font-weight: 600; }
  .menu button:hover:not(:disabled) { background: var(--soft); }
  @media (max-width: 1060px) { .tab { padding: 0 9px; font-size: 14px; } .tab.big { padding: 0 11px; font-size: 15px; } }
</style>
