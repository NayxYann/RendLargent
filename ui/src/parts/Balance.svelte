<script lang="ts">
  // La balance : ce que chacun doit porter, face à ce que chacun a payé.
  // Le décalage entre les deux barres est exactement ce qui reste à virer.
  import { euros, percent } from '../lib/format'
  import { name } from '../lib/state.svelte'
  import type { Couple, Pair } from '../lib/types'
  let { c }: { c: Couple } = $props()

  const at = (v: number) => (c.total ? (v / c.total) * 100 : 50)
  const gap = $derived({ from: Math.min(at(c.share[0]), at(c.paid[0])), size: Math.abs(at(c.paid[0]) - at(c.share[0])) })
  let w = $state(600)
  const fits = (v: number, need: number) => (at(v) / 100) * w > need
</script>

{#snippet bar(label: string, values: Pair, detail: (i: number) => string)}
  <div class="label">{label}</div>
  <div class="track">
    {#each values as v, i (i)}
      {#if v > 0}
        <div class="part p{i + 1}" style:width="{at(v)}%" title="{name(i + 1)} : {euros(v)}">
          {#if fits(v, 190)}<b>{name(i + 1)}</b>{/if}
          {#if fits(v, 84)}<span class="num">{euros(v)}</span>{/if}
          {#if detail(i) && fits(v, 270)}<span class="num pc">{detail(i)}</span>{/if}
        </div>
      {/if}
    {/each}
  </div>
{/snippet}

<div class="balance" bind:clientWidth={w}>
  {@render bar('Part de chacun, selon les revenus', c.share, (i) => percent(c.percent[i]))}
  <div class="gap" aria-hidden="true">
    {#if c.balance}
      <span class="bracket" style:left="{gap.from}%" style:width="{gap.size}%"></span>
      <span class="amount num" style:left="{Math.min(Math.max(gap.from + gap.size / 2, 14), 86)}%">{euros(Math.abs(c.balance))} avancés par {name(c.balance > 0 ? 1 : 2)}</span>
    {/if}
  </div>
  {@render bar('Ce que chacun a payé', c.paid, () => '')}
</div>

<style>
  .label { font-size: 14px; font-weight: 600; margin-bottom: 5px; }
  .track { display: flex; gap: 2px; height: 46px; }
  .part { display: flex; align-items: center; gap: 10px; min-width: 3px; padding: 0 13px; white-space: nowrap; border-radius: 4px; transition: width 0.35s cubic-bezier(0.3, 0.8, 0.3, 1); }
  .part:first-child { border-top-left-radius: 12px; border-bottom-left-radius: 12px; }
  .part:last-child { border-top-right-radius: 12px; border-bottom-right-radius: 12px; justify-content: flex-end; }
  .part:only-child { justify-content: flex-start; }
  .p1 { background: var(--p1); color: var(--on-p1); }
  .p2 { background: var(--p2); color: var(--on-p2); }
  .part:not(:has(*)) { padding: 0; }
  .num { font-weight: 650; }
  .pc { font-weight: 500; font-size: 14px; }
  .gap { position: relative; height: 44px; margin: 4px 0; }
  .bracket { position: absolute; top: 0; height: 12px; border: 2px solid var(--ink); border-top: 0; border-radius: 0 0 5px 5px; transition: left 0.35s, width 0.35s; }
  .amount { position: absolute; top: 15px; transform: translateX(-50%); white-space: nowrap; font-size: 15px; }
</style>
