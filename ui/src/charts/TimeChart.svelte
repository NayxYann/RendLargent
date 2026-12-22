<script lang="ts">
  // Évolution par mois : barres côte à côte, barres empilées ou courbes.
  import { cap, euros, monthName, monthShort, round, sum } from '../lib/format'
  let { months, series, kind, current = '', height = 230 }: {
    months: string[]; series: { name: string; color: string; values: number[] }[]
    kind: 'barres' | 'pile' | 'courbe'; current?: string; height?: number
  } = $props()

  let w = $state(600)
  let on = $state(-1)
  const L = 66, T = 10, B = 26

  const scale = $derived.by(() => {
    const vals = kind === 'pile' ? months.map((_, i) => sum(series.map((s) => s.values[i]))) : series.flatMap((s) => s.values)
    const hi = Math.max(0, ...vals), lo = Math.min(0, ...vals)
    const raw = (hi - lo || 10000) / 4
    const mag = 10 ** Math.floor(Math.log10(raw))
    const step = Math.max([1, 2, 2.5, 5, 10].map((k) => k * mag).find((s) => s >= raw)!, 100)
    const max = Math.ceil(hi / step) * step, min = Math.floor(lo / step) * step
    const top = max === min ? step : max
    return { min, max: top, ticks: Array.from({ length: Math.round((top - min) / step) + 1 }, (_, i) => min + i * step) }
  })
  const y = (v: number) => T + ((scale.max - v) / (scale.max - scale.min)) * (height - T - B)
  const slot = $derived((w - L - 8) / Math.max(months.length, 1))
  const x = (i: number) => L + slot * (i + 0.5)
  const bar = $derived(Math.min(kind === 'pile' ? 30 : 20, (slot * 0.72) / (kind === 'pile' ? 1 : series.length)))
  const every = $derived(Math.ceil(46 / slot))

  /** Rectangle arrondi seulement du côté de la valeur. */
  function rect(cx: number, v0: number, v1: number, wide: number, cap: boolean) {
    const a = y(v0), b = y(v1)
    const h = Math.abs(a - b)
    if (h < 0.5) return ''
    const r = cap ? Math.min(4, wide / 2, h) : 0
    const s = b < a ? 1 : -1
    const l = cx - wide / 2, rr = cx + wide / 2
    return `M${l} ${a}V${b + s * r}Q${l} ${b} ${l + r} ${b}H${rr - r}Q${rr} ${b} ${rr} ${b + s * r}V${a}Z`
  }
  const stacked = $derived(
    months.map((_, i) => {
      let at = 0
      const tops = series.map((s) => ({ from: at, to: (at += s.values[i]) }))
      const last = tops.findLastIndex((t) => t.to > t.from)
      return tops.map((t, k) => ({ ...t, last: k === last }))
    }),
  )
  function move(e: PointerEvent & { currentTarget: SVGSVGElement }) {
    const px = e.clientX - e.currentTarget.getBoundingClientRect().left
    const i = Math.floor((px - L) / slot)
    on = i >= 0 && i < months.length ? i : -1
  }
</script>

<div class="chart" bind:clientWidth={w}>
  {#if series.length > 1}
    <div class="legend">
      {#each series as s (s.name)}<span class="row"><span class={['dot', { round: kind === 'courbe' }]} style:background={s.color}></span>{s.name}</span>{/each}
    </div>
  {/if}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <svg width={w} {height} role="img" onpointermove={move} onpointerleave={() => (on = -1)}
    aria-label={series.map((s) => `${s.name} : ${months.map((m, i) => `${monthName(m)} ${euros(s.values[i])}`).join(', ')}`).join('. ')}>
    {#if on >= 0}<rect x={L + slot * on} y={T} width={slot} height={height - T - B} class="hover" rx="6" />{/if}
    {#each scale.ticks as t (t)}
      <line class={{ zero: t === 0 }} x1={L} x2={w - 8} y1={y(t)} y2={y(t)} />
      <text x={L - 10} y={y(t) + 4} text-anchor="end">{round(t)}</text>
    {/each}
    {#each months as m, i (m)}
      {#if (months.length - 1 - i) % every === 0}<text class={{ now: m === current }} x={x(i)} y={height - 7} text-anchor="middle">{monthShort(m)}</text>{/if}
    {/each}
    {#if kind === 'barres'}
      {#each series as s, k (s.name)}
        {#each s.values as v, i (i)}
          <path d={rect(x(i) + (k - (series.length - 1) / 2) * (bar + 2), 0, v, bar, true)} style:fill={s.color} />
        {/each}
      {/each}
    {:else if kind === 'pile'}
      {#each stacked as col, i (i)}
        {#each col as c, k (k)}
          <path d={rect(x(i), c.from, c.to, bar, c.last)} style:fill={series[k].color} class="seg" />
        {/each}
      {/each}
    {:else}
      {#each series as s (s.name)}
        <polyline points={s.values.map((v, i) => `${x(i)},${y(v)}`).join(' ')} style:stroke={s.color} />
        {#each s.values as v, i (i)}
          {#if i === on || i === s.values.length - 1}<circle cx={x(i)} cy={y(v)} r="5" style:fill={s.color} />{/if}
        {/each}
      {/each}
    {/if}
  </svg>
  {#if on >= 0}
    <div class="tip" style:left="{Math.min(Math.max(x(on), 118), w - 118)}px">
      <b>{cap(monthName(months[on]))}</b>
      {#each series as s (s.name)}<span class="row"><span class="dot" style:background={s.color}></span><span class="grow">{s.name}</span><span class="num">{euros(s.values[on])}</span></span>{/each}
      {#if kind === 'pile' && series.length > 1}<span class="row total"><span class="grow">Total</span><span class="num">{euros(sum(series.map((s) => s.values[on])))}</span></span>{/if}
    </div>
  {/if}
</div>

<style>
  .chart { position: relative; min-width: 0; }
  svg { display: block; }
  .legend { display: flex; flex-wrap: wrap; gap: 4px 18px; margin-bottom: 8px; font-size: 14px; }
  .legend .row { gap: 7px; }
  line { stroke: var(--line); }
  line.zero { stroke: var(--ink2); }
  text { font-size: 12.5px; fill: var(--ink2); font-variant-numeric: tabular-nums; }
  text.now { fill: var(--ink); font-weight: 700; }
  polyline { fill: none; stroke-width: 2.5; stroke-linejoin: round; stroke-linecap: round; }
  circle, .seg { stroke: var(--card); stroke-width: 2; }
  .seg { stroke-width: 1.5; }
  .hover { fill: var(--soft); }
  .tip { position: absolute; bottom: calc(100% - 34px); transform: translateX(-50%); z-index: 6; display: grid; gap: 3px; width: 226px; padding: 10px 13px; border-radius: 11px; background: var(--card); border: 1px solid var(--line); box-shadow: 0 12px 30px -12px rgb(0 0 0 / 0.45); font-size: 13.5px; pointer-events: none; }
  .tip .row { gap: 8px; }
  .total { border-top: 1px solid var(--line); padding-top: 4px; font-weight: 700; }
</style>
