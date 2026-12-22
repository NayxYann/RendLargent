<script lang="ts">
  // Deux mois côte à côte, ligne par ligne.
  import { cap, euros, monthName, signed } from '../lib/format'
  import { app } from '../lib/state.svelte'
  import type { HistoryRow } from '../lib/types'
  interface Line { label: string; color?: string; value: (r: HistoryRow) => number; strong?: boolean; moreIsGood?: boolean }
  let { lines, title }: { lines: Line[]; title: string } = $props()

  let a = $state('')
  let b = $state('')
  const months = $derived(app.history.map((h) => h.month))
  const right = $derived(months.includes(b) ? b : app.month)
  const left = $derived(months.includes(a) ? a : (months.filter((m) => m < right).at(-1) ?? right))
  const rowA = $derived(app.history.find((h) => h.month === left))
  const rowB = $derived(app.history.find((h) => h.month === right))
  const rows = $derived(
    rowA && rowB
      ? lines.map((l) => ({ ...l, x: l.value(rowA), y: l.value(rowB) })).filter((l) => l.strong || l.x || l.y)
      : [],
  )
</script>

<section class="card">
  <div class="head"><h2>{title}</h2></div>
  {#if months.length < 2}
    <p class="empty">La comparaison sera possible dès le deuxième mois.</p>
  {:else if rowA && rowB}
    <table>
      <thead>
        <tr>
          <th>Poste</th>
          <th class="r"><select class="input compact" aria-label="Premier mois" value={left} onchange={(e) => (a = e.currentTarget.value)}>{#each months as m (m)}<option value={m}>{cap(monthName(m))}</option>{/each}</select></th>
          <th class="r"><select class="input compact" aria-label="Second mois" value={right} onchange={(e) => (b = e.currentTarget.value)}>{#each months as m (m)}<option value={m}>{cap(monthName(m))}</option>{/each}</select></th>
          <th class="r">Écart</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as l (l.label)}
          {const d = $derived(l.y - l.x)}
          <tr class={{ strong: l.strong }}>
            <td><span class="row">{#if l.color}<span class="dot" style:background={l.color}></span>{/if}{l.label}</span></td>
            <td class="r num">{euros(l.x)}</td>
            <td class="r num">{euros(l.y)}</td>
            <td class="r num {d === 0 ? 'muted' : d > 0 === !!l.moreIsGood ? 'good' : 'bad'}">{d ? signed(d) : 'identique'}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<style>
  th.r select { width: auto; margin-left: auto; font-weight: 600; }
  .strong td { font-weight: 700; }
</style>
