<script lang="ts">
  import { cap, euros, monthName, of } from '../lib/format'
  import { app, go, hidden, name } from '../lib/state.svelte'
  import type { HistoryRow } from '../lib/types'
  import TimeChart from '../charts/TimeChart.svelte'
  import Band from '../parts/Band.svelte'
  import Icon from '../parts/Icon.svelte'
  import Segmented from '../parts/Segmented.svelte'
  import NotStarted from '../parts/NotStarted.svelte'

  const s = $derived(app.boot!.settings)
  const secret = $derived([1, 2].some(hidden))
  // Sans le budget privé de l'autre, le total du foyer serait faux : on ne le propose pas.
  const scope = $derived(secret && (app.scope === 0 || hidden(app.scope)) ? app.boot!.session! : app.scope)
  const both = $derived(scope === 0)
  function global(r: Pick<HistoryRow, 'couple' | 'personal'>) {
    const [a, b] = r.personal
    const p = r.personal[scope - 1]
    return both
      ? { income: a.income + b.income, common: r.couple.total, own: a.expenses + b.expenses, rest: a.rest + b.rest, saved: a.saved + b.saved }
      : { income: p.income, common: p.share, own: p.expenses, rest: p.rest, saved: p.saved }
  }
  const v = $derived(app.view!)
  const g = $derived(global(v))
  const rows = $derived(app.history.slice(-12))
  const months = $derived(rows.map((r) => r.month))
  const all = $derived(rows.map(global))
  const saved = $derived(s.savings ? g.saved : 0)
  const parts = $derived(
    [
      { label: both ? 'Dépenses communes' : 'Participation aux dépenses communes', value: g.common, color: 'var(--c6)' },
      { label: 'Dépenses personnelles', value: g.own, color: 'var(--c4)' },
      { label: 'Épargne', value: Math.max(saved, 0), color: 'var(--c3)' },
      { label: 'Disponible', value: Math.max(g.rest - Math.max(saved, 0), 0), color: 'var(--c2)' },
    ].filter((p) => p.value > 0),
  )
  const whole = $derived(parts.reduce((a, p) => a + p.value, 0))
</script>

<Band>
  {#snippet actions()}
    <Segmented onband label="Vue de" value={scope} onchange={(x) => (app.scope = x)} options={[...(secret ? [] : [{ value: 0, label: 'Le foyer' }]), ...[1, 2].filter((n) => !hidden(n)).map((n) => ({ value: n, label: name(n), color: `var(--p${n})` }))]} />
  {/snippet}
  {#if v.exists}
    <p class="big">{both ? 'Reste disponible à deux :' : `Reste disponible ${of(name(scope))} :`} <span class="num">{euros(g.rest)}</span></p>
    <p class="sub">{both ? `Les budgets personnels ${of(name(1))} et ${of(name(2))} réunis.` : `Sa participation aux dépenses communes et ses dépenses personnelles.`}</p>
  {/if}
</Band>

<main>
  {#if !v.exists}
    <NotStarted />
  {:else}
    <section class="card">
      <div class="head"><h2>Où sont passés les {euros(g.income)} de {monthName(app.month)}</h2></div>
      {#if whole}
        <div class="flow" role="img" aria-label={parts.map((p) => `${p.label} ${euros(p.value)}`).join(', ')}>{#each parts as p (p.label)}<span style:flex-grow={p.value} style:background={p.color}></span>{/each}</div>
        <div class="legend">
          {#each parts as p (p.label)}<div><span class="row"><span class="dot" style:background={p.color}></span>{p.label}</span><b class="num">{euros(p.value)}</b></div>{/each}
        </div>
      {:else}<p class="empty">Ajoutez vos revenus et vos dépenses pour voir le résultat ici.</p>{/if}
      {#if g.rest < 0}<p class="note warn"><Icon name="alert" /><span>Les dépenses dépassent les revenus de {euros(-g.rest)} ce mois-ci.</span></p>{/if}
    </section>
    <div class="grid">
      <section class="card">
        <div class="head"><h2>Revenus, dépenses et reste</h2></div>
        <TimeChart kind="courbe" {months} current={app.month} height={270} series={[
          { name: 'Revenus', color: 'var(--in)', values: all.map((x) => x.income) },
          { name: 'Dépenses', color: 'var(--out)', values: all.map((x) => x.common + x.own) },
          { name: 'Reste disponible', color: 'var(--ink)', values: all.map((x) => x.rest) },
        ]} />
      </section>
      <section class="card">
        <div class="head"><h2>Dépenses communes et personnelles</h2></div>
        <TimeChart kind="pile" {months} current={app.month} height={270} series={[
          { name: both ? 'Communes' : 'Participation', color: 'var(--c6)', values: all.map((x) => x.common) },
          { name: 'Personnelles', color: 'var(--c4)', values: all.map((x) => x.own) },
        ]} />
      </section>
    </div>
    <section class="card">
      <div class="head"><h2>Tous les mois</h2></div>
      <table>
        <thead><tr><th>Mois</th><th class="r">Revenus</th><th class="r">{both ? 'Dépenses communes' : 'Participation'}</th><th class="r">Dépenses personnelles</th><th class="r">Reste disponible</th></tr></thead>
        <tbody>
          {#each [...app.history].reverse() as r (r.month)}
            {const x = $derived(global(r))}
            <tr class={{ here: r.month === app.month }}>
              <td><button type="button" class="link" onclick={() => go(r.month)}>{cap(monthName(r.month))}</button>{#if r.closed}<span class="lock" title="Clôturé"><Icon name="lock" size={13} /></span>{/if}</td>
              <td class="r num">{euros(x.income)}</td><td class="r num">{euros(x.common)}</td><td class="r num">{euros(x.own)}</td>
              <td class={['r num', { bad: x.rest < 0 }]}>{euros(x.rest)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
</main>

<style>
  .big { margin-top: 22px; font-family: var(--display); font-size: clamp(27px, 3.4vw, 40px); font-weight: 700; line-height: 1.12; letter-spacing: -0.02em; max-width: none; }
  .sub { margin-top: 7px; color: rgb(255 255 255 / 0.86); }
  .flow { display: flex; gap: 2px; height: 28px; }
  .flow span { border-radius: 4px; min-width: 3px; }
  .legend { display: flex; flex-wrap: wrap; gap: 10px 34px; margin-top: 13px; }
  .legend .row { gap: 7px; font-size: 14px; }
  .legend b { font-size: 18px; margin-left: 17px; }
  .note { margin-top: 14px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(480px, 100%), 1fr)); gap: 18px; }
  .here td { background: var(--soft); font-weight: 700; }
  .lock { margin-left: 7px; color: var(--ink2); vertical-align: -1px; }
</style>
