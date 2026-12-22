<script lang="ts">
  import { api } from '../lib/api'
  import { cap, day, euros, monthName, plural, sum } from '../lib/format'
  import { app, category, go, guard, name, type Page } from '../lib/state.svelte'
  import type { Kind, Op } from '../lib/types'
  import Band from '../parts/Band.svelte'
  import Icon from '../parts/Icon.svelte'

  let text = $state('')
  let kind = $state<Kind | ''>('')
  let person = $state(0)
  let from = $state('')
  let to = $state('')
  let found = $state<Op[]>([])
  const months = $derived(app.boot!.months.map((m) => m.id))
  const kinds: Record<Kind, string> = { commune: 'Dépense commune', personnelle: 'Dépense personnelle', revenu: 'Revenu du couple', revenu_perso: 'Revenu personnel' }

  $effect(() => {
    // Relancée à chaque frappe et après chaque modification.
    const q = { text, kind: kind || null, person: person || null, from: from || null, to: to || null }
    void app.view
    let live = true
    guard(async () => {
      const r = await api<Op[]>('search', q)
      if (live) found = r
    })
    return () => { live = false }
  })
  // Les opérations du conjoint restent cachées si son suivi est désactivé.
  const s = $derived(app.boot!.settings)
  const shown = $derived(found.filter((o) => s.partner || o.person === s.me || o.kind === 'commune' || o.kind === 'revenu'))
  function open(o: Op) {
    app.page = (o.kind === 'personnelle' || o.kind === 'revenu_perso' ? 'perso' : 'couple') as Page
    if (app.page === 'perso') app.who = o.person
    app.charts = false
    go(o.month)
  }
</script>

<Band months={false} title="Retrouver une opération">
  <div class="fields">
    <!-- svelte-ignore a11y_autofocus -->
    <input class="input main" type="search" autofocus placeholder="Nom, catégorie, note ou montant" aria-label="Rechercher" bind:value={text} />
    <select class="input" aria-label="Type" bind:value={kind}><option value="">Tous les types</option>{#each Object.entries(kinds) as [k, l] (k)}<option value={k}>{l}</option>{/each}</select>
    <select class="input" aria-label="Personne" bind:value={person}><option value={0}>Les deux personnes</option><option value={1}>{name(1)}</option><option value={2}>{name(2)}</option></select>
    <select class="input" aria-label="Depuis" bind:value={from}><option value="">Depuis le début</option>{#each months as m (m)}<option value={m}>Depuis {monthName(m)}</option>{/each}</select>
    <select class="input" aria-label="Jusqu'à" bind:value={to}><option value="">Jusqu'à la fin</option>{#each months as m (m)}<option value={m}>Jusqu'à {monthName(m)}</option>{/each}</select>
  </div>
</Band>

<main>
  <section class="card">
    {#if shown.length}
      <div class="head"><h2>{plural(shown.length, 'opération', 'opérations')}{found.length >= 500 ? ' (les 500 plus récentes)' : ''}</h2>
        {#if kind}<b class="num">Total {euros(sum(shown.map((o) => o.amount)))}</b>{/if}</div>
      <table>
        <thead><tr><th>Mois</th><th>Date</th><th>Nom</th><th>Type</th><th>Catégorie</th><th>Personne</th><th class="r">Montant</th></tr></thead>
        <tbody>
          {#each shown as o (o.id)}
            <tr>
              <td><button type="button" class="link" title="Ouvrir ce mois" onclick={() => open(o)}>{cap(monthName(o.month))}</button></td>
              <td class="muted">{day(o.date)}</td>
              <td><b>{o.name}</b>{#if o.note}<div class="muted small">{o.note}</div>{/if}</td>
              <td>{kinds[o.kind]}</td>
              <td><span class="row"><span class="dot" style:background="var(--c{category(o.categoryId)?.color ?? 8})"></span>{category(o.categoryId)?.name}</span></td>
              <td><span class="row"><span class="dot round" style:background="var(--p{o.person})"></span>{name(o.person)}</span></td>
              <td class="r num">{euros(o.amount)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <div class="empty"><Icon name="search" size={26} /><p>Aucune opération ne correspond.</p></div>
    {/if}
  </section>
</main>

<style>
  .fields { display: flex; flex-wrap: wrap; gap: 10px; margin-top: 18px; }
  .fields .input { flex: 1 1 165px; width: auto; border-color: transparent; color: var(--ink); }
  .fields .main { flex: 3 1 300px; }
</style>
