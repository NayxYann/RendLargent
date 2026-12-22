<script lang="ts">
  import { monthName, of } from '../lib/format'
  import { app, name } from '../lib/state.svelte'
  import type { HistoryRow } from '../lib/types'
  import Compare from '../charts/Compare.svelte'
  import Donut from '../charts/Donut.svelte'
  import TimeChart from '../charts/TimeChart.svelte'

  const i = $derived(app.who - 1)
  const rows = $derived(app.history.slice(-12))
  const months = $derived(rows.map((r) => r.month))
  const now = $derived(app.history.find((r) => r.month === app.month))
  const cats = $derived(app.boot!.categories.filter((c) => c.kind === 'personnelle'))
  const amount = (r: HistoryRow, id: number) => r.personalByCategory.find((x) => x.person === app.who && x.categoryId === id)?.amount ?? 0
  const lines = $derived([
    { label: 'Revenus personnels', value: (r: HistoryRow) => r.personal[i].income, strong: true, moreIsGood: true },
    { label: 'Participation aux dépenses communes', value: (r: HistoryRow) => r.personal[i].share, strong: true },
    { label: 'Dépenses personnelles', value: (r: HistoryRow) => r.personal[i].expenses, strong: true },
    ...cats.map((c) => ({ label: c.name, color: `var(--c${c.color})`, value: (r: HistoryRow) => amount(r, c.id) })),
    { label: 'Reste disponible', value: (r: HistoryRow) => r.personal[i].rest, strong: true, moreIsGood: true },
  ])
</script>

<div class="grid">
  <section class="card">
    <div class="head"><h2>Dépenses personnelles {of(name(app.who))}, {monthName(app.month)}</h2></div>
    <Donut title="Dépenses personnelles par catégorie" items={now ? cats.map((c) => ({ label: c.name, color: `var(--c${c.color})`, value: amount(now, c.id) })) : []} />
  </section>
  <section class="card">
    <div class="head"><h2>Évolution des dépenses personnelles</h2></div>
    <TimeChart kind="courbe" {months} current={app.month} series={[{ name: 'Dépenses personnelles', color: 'var(--out)', values: rows.map((r) => r.personal[i].expenses) }]} />
  </section>
  <section class="card">
    <div class="head"><h2>Revenus face aux dépenses</h2></div>
    <TimeChart kind="barres" {months} current={app.month} series={[
      { name: 'Revenus personnels', color: 'var(--in)', values: rows.map((r) => r.personal[i].income) },
      { name: 'Participation et dépenses', color: 'var(--out)', values: rows.map((r) => r.personal[i].share + r.personal[i].expenses) },
    ]} />
  </section>
  <section class="card">
    <div class="head"><h2>Reste disponible, mois par mois</h2></div>
    <TimeChart kind="barres" {months} current={app.month} series={[{ name: 'Reste disponible', color: `var(--p${app.who})`, values: rows.map((r) => r.personal[i].rest) }]} />
  </section>
</div>
<Compare title="Comparer deux mois" {lines} />

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(480px, 100%), 1fr)); gap: 18px; }
</style>
