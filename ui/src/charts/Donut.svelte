<script lang="ts">
  // Diagramme circulaire : la légende donne toujours nom, montant et part.
  import { euros, sum } from '../lib/format'
  let { items, title }: { items: { label: string; color: string; value: number }[]; title: string } = $props()

  const total = $derived(sum(items.map((i) => i.value)))
  const slices = $derived.by(() => {
    const sorted = items.filter((i) => i.value > 0).sort((a, b) => b.value - a.value)
    const rest = sorted.slice(8)
    return rest.length > 1 ? [...sorted.slice(0, 8), { label: `${rest.length} autres catégories`, color: 'var(--c8)', value: sum(rest.map((r) => r.value)) }] : sorted
  })
  let on = $state(-1)
  const R = 78
  const C = 2 * Math.PI * R
  const arcs = $derived.by(() => {
    let at = 0
    return slices.map((s) => {
      const len = (s.value / total) * C
      const a = { at, len }
      at += len
      return a
    })
  })
  const share = (v: number) => `${((v / total) * 100).toFixed(1).replace('.', ',')}\u00a0%`
</script>

{#if !total}
  <p class="empty">Rien à montrer pour ce mois.</p>
{:else}
  <div class="donut">
    <svg viewBox="0 0 200 200" role="img" aria-label="{title} : {slices.map((s) => `${s.label} ${share(s.value)}`).join(', ')}">
      <g transform="rotate(-90 100 100)">
        {#each slices as s, i (s.label)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <circle cx="100" cy="100" r={R} fill="none" style:stroke={s.color} stroke-width={on === i ? 34 : 28}
            stroke-dasharray="{Math.max(arcs[i].len - (slices.length > 1 ? 2 : 0), 0.8)} {C}" stroke-dashoffset={-arcs[i].at}
            opacity={on < 0 || on === i ? 1 : 0.35} onpointerenter={() => (on = i)} onpointerleave={() => (on = -1)} />
        {/each}
      </g>
      <text x="100" y="94" text-anchor="middle" class="cap">{on < 0 ? 'Total' : share(slices[on].value)}</text>
      <text x="100" y="116" text-anchor="middle" class="val num">{euros(on < 0 ? total : slices[on].value)}</text>
    </svg>
    <ul>
      {#each slices as s, i (s.label)}
        <li class={{ off: on >= 0 && on !== i }} onpointerenter={() => (on = i)} onpointerleave={() => (on = -1)}>
          <span class="dot" style:background={s.color}></span><span class="grow">{s.label}</span>
          <span class="num">{euros(s.value)}</span><span class="num share">{share(s.value)}</span>
        </li>
      {/each}
    </ul>
  </div>
{/if}

<style>
  .donut { display: grid; grid-template-columns: minmax(150px, 210px) minmax(0, 1fr); gap: 22px; align-items: center; }
  svg { width: 100%; }
  circle { transition: stroke-width 0.12s, opacity 0.12s; }
  .cap { font-size: 12px; fill: var(--ink2); }
  .val { font-size: 19px; font-weight: 650; fill: var(--ink); }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; align-items: center; gap: 9px; padding: 4px 0; font-size: 14px; }
  li.off { opacity: 0.45; }
  .share { width: 58px; text-align: right; color: var(--ink2); }
</style>
