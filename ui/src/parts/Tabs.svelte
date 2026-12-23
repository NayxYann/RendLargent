<script lang="ts">
  // Onglets : clic pour ouvrir, glisser pour ranger, tirer hors de la barre pour
  // une nouvelle fenêtre, ou lâcher sur les onglets d'une autre pour les réunir.
  // Clic droit : les mêmes actions.
  import type { IconName } from '../lib/icons'
  import type { TabId } from '../lib/types'
  import { inApp } from '../lib/api'
  import { app, guard, reload } from '../lib/state.svelte'
  import { collect, drop, follow, here, hover, isMain, label, moveTab, on, type Hover } from '../lib/windows'
  import Icon from './Icon.svelte'

  export interface Tab { id: TabId; label: string; icon: IconName; color: string }
  let { tabs, all }: { tabs: Tab[]; all: Record<TabId, Tab> } = $props()

  const layout = $derived(app.boot!.layout)
  let bar: HTMLElement
  let drag = $state<{ id: TabId; dx: number; x: number; y: number; to: number; tear: boolean } | null>(null)
  let from = { x: 0, y: 0, i: -1, lefts: [] as number[], widths: [] as number[] }
  let menu = $state<{ id: TabId; x: number; y: number } | null>(null)
  let moved = false
  /** Une fenêtre détachée peut toujours perdre un onglet ; la principale en garde un. */
  const canLeave = $derived(!isMain || tabs.length > 1)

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
    drag = { id: tabs[from.i].id, dx, x: e.clientX, y: e.clientY, to, tear: canLeave && (outside(e.clientX, e.clientY) || e.clientY > bar.getBoundingClientRect().bottom + 55) }
  }
  const outside = (x: number, y: number) => x < -15 || x > innerWidth + 15 || y < -15 || y > innerHeight + 15
  function up() {
    const d = drag
    const i = from.i
    cancel()
    if (!d) return
    if (!d.tear) { if (d.to !== i) place(i, d.to); return }
    guard(async () => {
      if (await drop(d.id)) return
      if (tabs.length > 1) await send(d.id, 'new', null, true)
      else if (outside(d.x, d.y)) await follow()
    })
  }
  function cancel() {
    drag = null
    from.i = -1
  }
  async function send(id: TabId, to: string, before: TabId | null = null, atMouse = false) {
    await moveTab(id, to, before, atMouse)
    await reload()
  }
  function place(i: number, to: number) {
    const ids = tabs.map((t) => t.id)
    const id = ids[i]
    ids.splice(to, 0, ...ids.splice(i, 1))
    // Affiché tout de suite ; le moteur enregistre la même chose.
    const visible = new Set(ids)
    const next = [...ids]
    const list = isMain ? layout.tabs : layout.windows[here]
    const order = list.map((t) => (visible.has(t) ? next.shift()! : t))
    if (isMain) app.boot!.layout.tabs = order
    else app.boot!.layout.windows[here] = order
    guard(() => send(id, here, ids[to + 1] ?? null))
  }
  function step(i: number, by: number) {
    menu = null
    place(i, i + by)
  }
  function choose(f: (id: TabId) => Promise<unknown>) {
    const id = menu!.id
    menu = null
    guard(() => f(id))
  }
  /** Remis dans la principale, un onglet retrouve sa place d'avant. */
  const home = (id: TabId) => send(id, 'main', layout.tabs[layout.tabs.indexOf(id) + 1] ?? null)
  const others = $derived(Object.entries(layout.windows).filter(([slot]) => slot !== here))

  /** Décalage des autres onglets pendant le glissement. */
  function shift(i: number) {
    if (!drag) return 0
    if (i === from.i) return drag.dx
    if (drag.tear) return i > from.i ? -(from.widths[from.i] + 5) : 0
    if (i > from.i && i <= drag.to) return -(from.widths[from.i] + 5)
    if (i < from.i && i >= drag.to) return from.widths[from.i] + 5
    return 0
  }

  // Au-dehors, on interroge l'application : quelle fenêtre est sous la souris ?
  const tearing = $derived(drag?.tear ? drag.id : null)
  let over = $state(false)
  $effect(() => {
    const id = tearing
    over = false
    if (!id || !inApp) return
    const timer = setInterval(async () => { over = await hover(id).catch(() => false) }, 80)
    return () => clearInterval(timer)
  })
  // Et de l'autre côté : montrer où l'onglet se poserait, puis le recevoir.
  let mark = $state<number | null>(null)
  let fade: ReturnType<typeof setTimeout>
  function slotAt(x: number) {
    const rects = [...bar.querySelectorAll('.tab')].map((t) => t.getBoundingClientRect())
    const i = rects.filter((r) => r.left + r.width / 2 < x).length
    return { before: tabs[i]?.id ?? null, left: i < rects.length ? rects[i].left - 4 : (rects.at(-1)?.right ?? 0) + 1 }
  }
  $effect(() => {
    const offs = [
      on<Hover>('hover', (h) => {
        clearTimeout(fade)
        mark = h.window === label ? slotAt(h.x).left : null
        fade = setTimeout(() => (mark = null), 500)
      }),
      on<Hover>('dropped', (h) => {
        if (h.window !== label) return
        mark = null
        guard(() => send(h.page, here, slotAt(h.x).before))
      }),
    ]
    return () => offs.forEach((f) => f())
  })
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
  {#if !isMain}
    <button type="button" class="back" title={tabs.length > 1 ? 'Remettre ces onglets dans la fenêtre principale. Fermer la fenêtre fait la même chose.' : 'Remettre cet onglet dans la fenêtre principale. Fermer la fenêtre fait la même chose.'} onclick={() => guard(() => collect())}><Icon name="attach" size={17} />Remettre avec les autres</button>
  {/if}
</div>

{#if mark !== null}<div class="mark" style:left="{mark}px"></div>{/if}

{#if drag?.tear && !over && tabs.length > 1}
  <div class="ghost" style:left="{drag.x}px" style:top="{drag.y}px"><Icon name="window" size={17} />Ouvrir dans une nouvelle fenêtre</div>
{/if}

{#if menu}
  {const i = $derived(tabs.findIndex((t) => t.id === menu?.id))}
  <div class="menu" role="menu" style:left="{Math.min(menu.x, innerWidth - 320)}px" style:top="{menu.y}px">
    <button type="button" role="menuitem" disabled={tabs.length < 2} onclick={() => choose((id) => send(id, 'new'))}>Ouvrir dans une nouvelle fenêtre</button>
    {#each others as [slot, list] (slot)}
      <button type="button" role="menuitem" disabled={!canLeave} onclick={() => choose((id) => send(id, slot))}>Réunir avec {list.map((t) => all[t].label).join(' et ')}</button>
    {/each}
    {#if !isMain}<button type="button" role="menuitem" onclick={() => choose(home)}>Remettre dans la fenêtre principale</button>{/if}
    <button type="button" role="menuitem" disabled={i === 0} onclick={() => step(i, -1)}>Déplacer vers la gauche</button>
    <button type="button" role="menuitem" disabled={i === tabs.length - 1} onclick={() => step(i, 1)}>Déplacer vers la droite</button>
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
  .mark { position: fixed; top: 10px; z-index: 60; width: 4px; height: 46px; border-radius: 2px; background: var(--focus); pointer-events: none; }
  .menu { position: fixed; z-index: 60; display: grid; width: 310px; padding: 7px; border-radius: 13px; background: var(--card); border: 1px solid var(--line); box-shadow: 0 24px 60px -18px rgb(0 0 0 / 0.55); }
  .menu button { padding: 9px 11px; border: 0; border-radius: 8px; background: none; text-align: left; font-weight: 600; }
  .menu button:hover:not(:disabled) { background: var(--soft); }
  @media (max-width: 1060px) { .tab { padding: 0 9px; font-size: 14px; } .tab.big { padding: 0 11px; font-size: 15px; } }
</style>
