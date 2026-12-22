<script lang="ts">
  import { day, euros, fold, input, plural, sum } from '../lib/format'
  import { app, category, categoriesOf, familyOf, name, removeOp } from '../lib/state.svelte'
  import type { Kind, Op } from '../lib/types'
  import Amount from './Amount.svelte'
  import Icon from './Icon.svelte'

  let { ops, kind, month, person = 1, locked, showPerson = false, addLabel, emptyText }: {
    ops: Op[]; kind: Kind; month: string; person?: number; locked: boolean; showPerson?: boolean; addLabel: string; emptyText: string
  } = $props()

  let text = $state('')
  let cat = $state(0)
  let who = $state(0)
  let only = $state('')
  let sort = $state<'date' | 'name' | 'category' | 'amount'>('date')
  let desc = $state(false)

  const filtering = $derived(!!text.trim() || !!cat || !!who || !!only)
  const label = (o: Op) => category(o.categoryId)?.name ?? ''
  const shown = $derived.by(() => {
    const words = fold(text).split(/\s+/).filter(Boolean)
    const list = ops.filter(
      (o) =>
        (!cat || o.categoryId === cat) &&
        (!who || o.person === who) &&
        (!only || o.recurring === (only === 'r')) &&
        words.every((w) => fold(`${o.name} ${label(o)} ${o.note} ${input(o.amount)}`).includes(w)),
    )
    const by = {
      date: (a: Op, b: Op) => a.date.localeCompare(b.date) || a.id - b.id,
      name: (a: Op, b: Op) => a.name.localeCompare(b.name, 'fr'),
      category: (a: Op, b: Op) => label(a).localeCompare(label(b), 'fr'),
      amount: (a: Op, b: Op) => a.amount - b.amount,
    }[sort]
    list.sort((a, b) => (desc ? by(b, a) : by(a, b)))
    return list
  })
  const used = $derived(categoriesOf(familyOf(kind), cat).filter((c) => ops.some((o) => o.categoryId === c.id)))
  function by(k: typeof sort) {
    if (sort === k) desc = !desc
    else { sort = k; desc = k === 'amount' }
  }
  function open(op?: Op) {
    app.modal = { type: 'op', op, kind, month, person: op?.person ?? person }
  }
</script>

{#snippet header(k: typeof sort, title: string, right = false)}
  <th class={{ r: right }} aria-sort={sort === k ? (desc ? 'descending' : 'ascending') : 'none'}>
    <button type="button" onclick={() => by(k)}>{title}{#if sort === k}<span class={['arrow', { desc }]}><Icon name="down" size={14} /></span>{/if}</button>
  </th>
{/snippet}

{#if ops.length > 5}
  <div class="filters">
    <input class="input compact" type="search" placeholder="Filtrer ce mois" aria-label="Filtrer les opérations de ce mois" bind:value={text} />
    <select class="input compact" aria-label="Catégorie" bind:value={cat}>
      <option value={0}>Toutes les catégories</option>
      {#each used as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
    </select>
    {#if showPerson}
      <select class="input compact" aria-label="Payé par" bind:value={who}>
        <option value={0}>Payé par tous</option>
        <option value={1}>Payé par {name(1)}</option>
        <option value={2}>Payé par {name(2)}</option>
      </select>
    {/if}
    <select class="input compact" aria-label="Récurrence" bind:value={only}>
      <option value="">Toutes</option>
      <option value="r">Récurrentes</option>
      <option value="p">Ponctuelles</option>
    </select>
  </div>
{/if}

{#if !ops.length}
  <div class="empty">
    <p>{emptyText}</p>
    {#if !locked}<button type="button" class="btn" onclick={() => open()}><Icon name="add" />{addLabel}</button>{/if}
  </div>
{:else if !shown.length}
  <div class="empty">
    <p>Aucune opération ne correspond à ces filtres.</p>
    <button type="button" class="btn small" onclick={() => { text = ''; cat = 0; who = 0; only = '' }}>Effacer les filtres</button>
  </div>
{:else}
  <table>
    <thead>
      <tr>
        {@render header('date', 'Date')}
        {@render header('name', 'Nom')}
        {@render header('category', 'Catégorie')}
        {#if showPerson}<th>Payé par</th>{/if}
        {@render header('amount', 'Montant', true)}
        {#if !locked}<th class="tools"><span class="hidden">Actions</span></th>{/if}
      </tr>
    </thead>
    <tbody>
      {#each shown as o (o.id)}
        <tr>
          <td class="date">{day(o.date)}</td>
          <td class="name">
            {#if locked}<span>{o.name}</span>{:else}<button type="button" class="plain" title="Modifier" onclick={() => open(o)}>{o.name}</button>{/if}
            {#if o.recurring}<span class="rec" title="Revient chaque mois"><Icon name="repeat" size={14} /><span class="hidden">récurrente</span></span>{/if}
            {#if o.note}<div class="muted small">{o.note}</div>{/if}
          </td>
          <td><span class="row cat"><span class="dot" style:background="var(--c{category(o.categoryId)?.color ?? 8})"></span>{label(o)}</span></td>
          {#if showPerson}<td><span class="row cat"><span class="dot round" style:background="var(--p{o.person})"></span>{name(o.person)}</span></td>{/if}
          <td class="r"><Amount op={o} {locked} /></td>
          {#if !locked}
            <td class="tools">
              <button type="button" class="icon-btn" aria-label="Modifier {o.name}" title="Modifier" onclick={() => open(o)}><Icon name="edit" size={16} /></button>
              <button type="button" class="icon-btn" aria-label="Supprimer {o.name}" title="Supprimer" onclick={() => removeOp(o)}><Icon name="trash" size={16} /></button>
            </td>
          {/if}
        </tr>
      {/each}
    </tbody>
    <tfoot>
      <tr>
        <td colspan={showPerson ? 4 : 3}>{filtering ? `${plural(shown.length, 'opération affichée', 'opérations affichées')} sur ${ops.length}` : 'Total'}</td>
        <td class="r num">{euros(sum(shown.map((o) => o.amount)))}</td>
        {#if !locked}<td></td>{/if}
      </tr>
    </tfoot>
  </table>
{/if}

<style>
  .filters { display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 10px; }
  .filters .input { width: auto; flex: 1 1 130px; }
  th button { display: inline-flex; align-items: center; gap: 3px; border: 0; background: none; padding: 0; font-weight: 600; }
  th button:hover { color: var(--ink); }
  .arrow { transform: rotate(180deg); display: inline-grid; }
  .arrow.desc { transform: none; }
  .date { white-space: nowrap; color: var(--ink2); width: 78px; }
  .name { font-weight: 600; }
  .name .small { font-weight: 400; }
  .plain { border: 0; background: none; padding: 0; font-weight: 600; text-align: left; }
  .plain:hover { text-decoration: underline; text-underline-offset: 3px; }
  .rec { display: inline-grid; margin-left: 6px; color: var(--ink2); vertical-align: -2px; }
  .cat { gap: 8px; font-size: 14px; }
  td.r { white-space: nowrap; }
  .tools { width: 82px; text-align: right; white-space: nowrap; padding-left: 12px; }
  td.tools { padding-block: 2px; }
  tfoot td { font-weight: 700; border-top: 2px solid var(--line); padding-block: 11px; }
</style>
