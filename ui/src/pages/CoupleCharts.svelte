<script lang="ts">
  import { cap, monthName } from '../lib/format'
  import { app, name } from '../lib/state.svelte'
  import Compare from '../charts/Compare.svelte'
  import Donut from '../charts/Donut.svelte'
  import TimeChart from '../charts/TimeChart.svelte'

  const rows = $derived(app.history.slice(-12))
  const months = $derived(rows.map((r) => r.month))
  const now = $derived(app.history.find((r) => r.month === app.month))
  const cats = $derived(app.boot!.categories.filter((c) => c.kind === 'commune'))
  const lines = $derived([
    { label: 'Revenus du couple', value: (r: (typeof rows)[0]) => r.couple.income[0] + r.couple.income[1], strong: true, moreIsGood: true },
    { label: 'Dépenses communes', value: (r: (typeof rows)[0]) => r.couple.total, strong: true },
    ...cats.map((c) => ({ label: c.name, color: `var(--c${c.color})`, value: (r: (typeof rows)[0]) => r.commonByCategory.find((x) => x.categoryId === c.id)?.amount ?? 0 })),
    ...[0, 1].map((i) => ({ label: `Part de ${name(i + 1)}`, color: `var(--p${i + 1})`, value: (r: (typeof rows)[0]) => r.couple.share[i], strong: true })),
  ])
</script>

<div class="grid">
  <section class="card">
    <div class="head"><h2>Où va l'argent commun en {monthName(app.month)}</h2></div>
    <Donut title="Dépenses communes par catégorie" items={(now?.commonByCategory ?? []).map((x) => { const c = cats.find((k) => k.id === x.categoryId); return { label: c?.name ?? '', color: `var(--c${c?.color ?? 8})`, value: x.amount } })} />
  </section>
  <section class="card">
    <div class="head"><h2>Part de chacun, mois par mois</h2></div>
    <TimeChart kind="pile" {months} current={app.month} series={[0, 1].map((i) => ({ name: name(i + 1), color: `var(--p${i + 1})`, values: rows.map((r) => r.couple.share[i]) }))} />
  </section>
  <section class="card">
    <div class="head"><h2>Revenus et dépenses communes</h2></div>
    <TimeChart kind="barres" {months} current={app.month} series={[
      { name: 'Revenus du couple', color: 'var(--in)', values: rows.map((r) => r.couple.income[0] + r.couple.income[1]) },
      { name: 'Dépenses communes', color: 'var(--out)', values: rows.map((r) => r.couple.total) },
    ]} />
  </section>
  <section class="card">
    <div class="head"><h2>Évolution des dépenses communes</h2></div>
    <TimeChart kind="courbe" {months} current={app.month} series={[{ name: 'Dépenses communes', color: 'var(--out)', values: rows.map((r) => r.couple.total) }]} />
  </section>
</div>
<Compare title={cap('comparer deux mois')} {lines} />

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(480px, 100%), 1fr)); gap: 18px; }
</style>
