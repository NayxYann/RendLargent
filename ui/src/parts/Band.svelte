<script lang="ts">
  // Bandeau coloré de chaque onglet : le mois, ses actions, puis le chiffre clé.
  import type { Snippet } from 'svelte'
  import { cap, euros, monthName, monthOnly, monthShort, plural, shift } from '../lib/format'
  import { act, app, ask, go, name } from '../lib/state.svelte'
  import Icon from './Icon.svelte'
  let { months = true, title = '', actions, children }: { months?: boolean; title?: string; actions?: Snippet; children?: Snippet } = $props()

  let picking = $state(false)
  let year = $state(0)
  const info = $derived(new Map((app.boot?.months ?? []).map((m) => [m.id, m])))
  const closed = $derived(!!app.view?.closed)
  const exists = $derived(!!app.view?.exists)
  const cur = $derived(app.boot?.currentMonth ?? '')
  const first = $derived(app.boot?.months[0]?.id ?? cur)
  const last = $derived(app.boot?.months.at(-1)?.id ?? cur)
  // Un mois avant le premier, un mois après le dernier : toujours accessibles.
  const min = $derived(shift(first, -1))
  const max = $derived(shift(last, 1))

  function pick(m: string) {
    picking = false
    go(m)
  }
  function toggle() {
    if (closed) return void act('month_reopen', { month: app.month }, `${cap(monthName(app.month))} est rouvert.`)
    const due = app.view!.couple.remaining
    ask(
      `Clôturer ${monthName(app.month)} ?`,
      'Le mois reste consultable, mais plus rien ne peut y être modifié par erreur. Vous pourrez le rouvrir à tout moment.' +
        (due ? `\n\nÀ savoir : ${name(due > 0 ? 2 : 1)} doit encore ${euros(Math.abs(due))} à ${name(due > 0 ? 1 : 2)} pour ce mois. Notez le virement avant de clôturer si c'est réglé.` : ''),
      [{ label: 'Clôturer', run: () => act('month_close', { month: app.month }, `${cap(monthName(app.month))} est clôturé.`) }],
    )
  }
  // Motif de guilloche, comme sur les billets.
  const waves = Array.from({ length: 13 }, (_, k) => {
    const pts = Array.from({ length: 61 }, (_, i) => {
      const t = i / 60
      return `${(t * 640).toFixed(1)} ${(95 + Math.sin(t * Math.PI * 5 + k * 0.42) * (70 - k * 2.2) * (0.35 + 0.65 * t)).toFixed(1)}`
    })
    return `M${pts.join('L')}`
  })
</script>

<svelte:window
  onkeydown={(e) => {
    if (!months || app.modal || !e.altKey) return
    if (e.key === 'ArrowLeft' && app.month > min) { e.preventDefault(); go(shift(app.month, -1)) }
    if (e.key === 'ArrowRight' && app.month < max) { e.preventDefault(); go(shift(app.month, 1)) }
  }}
  onclick={(e) => { if (picking && !(e.target as Element).closest('.months')) picking = false }} />

<header>
  <svg class="guilloche" viewBox="0 0 640 190" preserveAspectRatio="xMaxYMid slice" aria-hidden="true">{#each waves as d, i (i)}<path {d} />{/each}</svg>
  <div class="inner">
    <div class="bar">
      {#if months}
        <div class="months">
          <button type="button" class="arrow" aria-label="Mois précédent" title="Mois précédent (Alt + ←)" disabled={app.month <= min} onclick={() => go(shift(app.month, -1))}><Icon name="back" size={22} /></button>
          <button type="button" class="month" aria-expanded={picking} title="Choisir un mois" onclick={() => { year = +app.month.slice(0, 4); picking = !picking }}>
            <h1>{cap(monthName(app.month))}</h1><Icon name="down" />
          </button>
          <button type="button" class="arrow" aria-label="Mois suivant" title="Mois suivant (Alt + →)" disabled={app.month >= max} onclick={() => go(shift(app.month, 1))}><Icon name="next" size={22} /></button>
          {#if picking}
            <div class="picker">
              <div class="row year">
                <button type="button" class="icon-btn" aria-label="Année précédente" disabled={`${year}-01` <= min} onclick={() => year--}><Icon name="back" /></button>
                <b class="grow num">{year}</b>
                <button type="button" class="icon-btn" aria-label="Année suivante" disabled={`${year}-12` >= max} onclick={() => year++}><Icon name="next" /></button>
              </div>
              <div class="grid">
                {#each Array.from({ length: 12 }, (_, i) => `${year}-${String(i + 1).padStart(2, '0')}`) as m (m)}
                  <button class={{ now: m === cur, new: !info.has(m) }} type="button" aria-label={monthName(m)} aria-current={m === app.month} disabled={m < min || m > max} onclick={() => pick(m)}>
                    {cap(monthShort(m))}{#if info.get(m)?.closed}<Icon name="lock" size={12} />{/if}
                  </button>
                {/each}
              </div>
            </div>
          {/if}
        </div>
        {#if app.month !== cur}<button type="button" class="chip" onclick={() => go(cur)}>Revenir à {monthOnly(cur)}</button>{/if}
        {#if exists}
          <button type="button" class="chip" onclick={toggle}><Icon name={closed ? 'lock' : 'unlock'} size={15} />{closed ? 'Clôturé, rouvrir' : 'Clôturer le mois'}</button>
        {/if}
      {:else}
        <h1>{title}</h1>
      {/if}
      <span class="grow"></span>
      {@render actions?.()}
    </div>
    {#if exists && !closed && app.view?.missing.length && months}
      {const list = $derived(app.view.missing)}
      <div class="missing">
        <Icon name="repeat" />
        <p class="grow">
          {plural(list.length, 'opération récurrente ajoutée', 'opérations récurrentes ajoutées')} dans un mois précédent
          {list.length > 1 ? 'manquent' : 'manque'} ici : {list.map((l) => `${l.name} (${euros(l.amount)})`).join(', ')}.
        </p>
        <button type="button" class="chip" onclick={() => act('missing_add', { month: app.month, series: list.map((l) => l.seriesId) })}>Ajouter</button>
        <button type="button" class="chip" onclick={() => act('missing_skip', { month: app.month, series: list.map((l) => l.seriesId) })}>Ignorer</button>
      </div>
    {/if}
    {@render children?.()}
  </div>
</header>

<style>
  header { position: relative; background: var(--accent); color: #fff; z-index: 2; }
  .guilloche { position: absolute; right: 0; top: 0; height: 100%; width: min(900px, 80%); opacity: 0.17; pointer-events: none; mask-image: linear-gradient(90deg, transparent, #000 60%); }
  .guilloche path { fill: none; stroke: #fff; stroke-width: 0.9; }
  .inner { position: relative; max-width: 1360px; margin: 0 auto; padding: 18px 28px 26px; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  .months { position: relative; display: flex; align-items: center; margin-left: -10px; }
  h1 { font-size: 25px; }
  .arrow, .month { border: 0; background: none; color: #fff; border-radius: 10px; padding: 6px; display: inline-flex; align-items: center; gap: 7px; }
  .arrow:hover:not(:disabled), .month:hover { background: rgb(255 255 255 / 0.14); }
  .chip { display: inline-flex; align-items: center; gap: 7px; min-height: 34px; padding: 0 13px; border: 1px solid rgb(255 255 255 / 0.4); border-radius: 10px; background: none; color: #fff; font-weight: 600; font-size: 14px; white-space: nowrap; }
  .chip:hover { background: rgb(255 255 255 / 0.14); }
  header :focus-visible { outline-color: #fff; }
  .picker { position: absolute; left: 10px; top: calc(100% + 8px); z-index: 20; width: 290px; padding: 12px; border-radius: 14px; background: var(--card); color: var(--ink); box-shadow: 0 24px 60px -18px rgb(0 0 0 / 0.55); }
  .picker :focus-visible { outline-color: var(--focus); }
  .year { text-align: center; margin-bottom: 8px; }
  .grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 5px; }
  .grid button { display: inline-flex; align-items: center; justify-content: center; gap: 5px; height: 40px; border: 1px solid transparent; border-radius: 9px; background: var(--soft); font-weight: 600; font-size: 14px; }
  .grid button:hover:not(:disabled) { border-color: var(--ink2); }
  .grid .new { background: none; color: var(--ink2); }
  .grid .now { border-color: var(--line); text-decoration: underline; text-underline-offset: 4px; }
  .grid [aria-current='true'] { background: var(--accent); color: #fff; }
  .missing { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; margin-top: 14px; padding: 10px 14px; border-radius: 12px; background: rgb(255 255 255 / 0.13); font-size: 14px; }
  .missing p { min-width: 260px; }
</style>
