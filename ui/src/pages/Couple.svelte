<script lang="ts">
  import { cap, day, euros, input, monthName, percent, plural } from '../lib/format'
  import { act, app, categoriesOf, category, go, name, toast, write, guard } from '../lib/state.svelte'
  import type { Transfer } from '../lib/types'
  import Balance from '../parts/Balance.svelte'
  import Band from '../parts/Band.svelte'
  import Icon from '../parts/Icon.svelte'
  import NotStarted from '../parts/NotStarted.svelte'
  import OpTable from '../parts/OpTable.svelte'
  import Amount from '../parts/Amount.svelte'
  import Segmented from '../parts/Segmented.svelte'
  import CoupleCharts from './CoupleCharts.svelte'

  const v = $derived(app.view!)
  const c = $derived(v.couple)
  const from = $derived(c.remaining > 0 ? 2 : 1)
  const to = $derived(3 - from)
  const common = $derived(v.ops.filter((o) => o.kind === 'commune'))
  const incomes = $derived(v.ops.filter((o) => o.kind === 'revenu'))
  const locked = $derived(v.closed)
  let why = $state(false)

  const cats = $derived(categoriesOf('revenu').filter((k) => incomes.some((o) => o.categoryId === k.id)))
  function add(kind: 'commune' | 'revenu', person = app.boot!.settings.me) {
    app.modal = { type: 'op', kind, month: app.month, person }
  }
  const removeTransfer = (t: Transfer) =>
    guard(async () => {
      await write('transfer_delete', { id: t.id })
      toast('Virement retiré.', { undo: () => act('transfer_add', { ...t, amount: input(t.amount) }) })
    })
</script>

<Band>
  {#snippet actions()}
    {#if v.exists}
      <Segmented onband label="Affichage" value={app.charts} onchange={(x) => (app.charts = x)} options={[{ value: false, label: 'Le mois' }, { value: true, label: 'Graphiques' }]} />
      {#if !locked}<button type="button" class="btn" title="Ctrl + N" onclick={() => add('commune')}><Icon name="add" />Ajouter une dépense</button>{/if}
    {/if}
  {/snippet}
  {#if v.exists}
    <div class="verdict">
      {#if !c.total}
        <p class="big">Aucune dépense commune pour l'instant</p>
      {:else if c.remaining}
        <p class="big">{name(from)} doit <span class="num">{euros(Math.abs(c.remaining))}</span> à {name(to)}</p>
        {#if !locked}<button type="button" class="btn" onclick={() => (app.modal = { type: 'transfer' })}><Icon name="transfer" />Noter le virement</button>{/if}
      {:else}
        <p class="big">Vous êtes à jour, personne ne doit rien</p>
      {/if}
    </div>
  {/if}
</Band>

<main>
  {#if !v.exists}
    <NotStarted />
  {:else if app.charts}
    <CoupleCharts />
  {:else}
    {#if c.provisional && c.total}
      <p class="note warn"><Icon name="alert" /><span>Aucun revenu n'est retenu pour {monthName(app.month)} : les dépenses sont partagées moitié-moitié en attendant. Ajoutez vos revenus pour obtenir la vraie répartition.</span></p>
    {/if}
    {#if c.total}
      <section class="card">
        <Balance {c} />
        <button type="button" class="link small why" aria-expanded={why} onclick={() => (why = !why)}>{why ? 'Masquer le calcul' : 'Comment est-ce calculé ?'}</button>
        {#if why}
          <ol>
            <li>Revenus retenus : {name(1)} {euros(c.counted[0])}, {name(2)} {euros(c.counted[1])}, soit {euros(c.counted[0] + c.counted[1])} à deux.</li>
            <li>
              {#if c.provisional}Sans revenu retenu, chacun porte provisoirement la moitié.
              {:else}{name(1)} apporte {percent(c.percent[0])} de ces revenus et {name(2)} {percent(c.percent[1])} : chacun porte la même proportion des {euros(c.total)} de dépenses communes, soit {euros(c.share[0])} et {euros(c.share[1])}.{/if}
            </li>
            <li>{name(1)} a payé {euros(c.paid[0])}, {name(2)} {euros(c.paid[1])}.
              {#if c.balance}{name(c.balance > 0 ? 1 : 2)} a avancé {euros(Math.abs(c.balance))} de plus que sa part : c'est ce que {name(c.balance > 0 ? 2 : 1)} doit lui rembourser.{:else}Chacun a payé exactement sa part.{/if}</li>
            {#if c.transferred[0] || c.transferred[1]}
              <li>Virements déjà notés : {#if c.transferred[0]}{name(1)} vers {name(2)} {euros(c.transferred[0])}{/if}{#if c.transferred[0] && c.transferred[1]}, {/if}{#if c.transferred[1]}{name(2)} vers {name(1)} {euros(c.transferred[1])}{/if}. {c.remaining ? `Il reste ${euros(Math.abs(c.remaining))} à virer.` : 'Le compte est bon.'}</li>
            {/if}
            <li>Le calcul se fait au centime près. L'arrondi a lieu une seule fois, sur le total : la somme des deux parts est toujours exacte.</li>
          </ol>
        {/if}
      </section>
    {/if}

    <div class="cols">
      <section class="card">
        <div class="head"><h2>Dépenses communes</h2>{#if common.length}<span class="muted small">{plural(common.length, 'dépense', 'dépenses')}</span>{/if}</div>
        <OpTable ops={common} kind="commune" month={app.month} person={app.boot!.settings.me} {locked} showPerson addLabel="Ajouter une dépense" emptyText="Loyer, électricité, internet… Ajoutez ce que vous payez à deux." />
      </section>

      <div class="stack">
        <section class="card">
          <div class="head"><h2>Revenus du couple</h2><b class="num">{euros(c.income[0] + c.income[1])}</b></div>
          {#each [1, 2] as p (p)}
            {const list = $derived(incomes.filter((o) => o.person === p))}
            <div class="who">
              <div class="row"><span class="dot round" style:background="var(--p{p})"></span><h3 class="grow">{name(p)}</h3>
                {#if !locked}<button type="button" class="icon-btn" aria-label="Ajouter un revenu pour {name(p)}" title="Ajouter un revenu" onclick={() => add('revenu', p)}><Icon name="add" /></button>{/if}</div>
              {#each list as o (o.id)}
                <div class={['line', { out: !v.counted.includes(o.categoryId) }]}>
                  <span class="grow">
                    {#if locked}{o.name}{:else}<button type="button" class="plain" title="Modifier" onclick={() => (app.modal = { type: 'op', op: o, kind: 'revenu', month: app.month, person: p })}>{o.name}</button>{/if}
                    {#if !v.counted.includes(o.categoryId)}<small>hors répartition</small>{/if}
                  </span>
                  <Amount op={o} {locked} />
                </div>
              {:else}<p class="muted small">Aucun revenu saisi.</p>{/each}
            </div>
          {/each}
          {#if cats.length}
            <fieldset disabled={locked}>
              <legend>Pris en compte dans la répartition</legend>
              {#each cats as k (k.id)}
                <label><input type="checkbox" checked={v.counted.includes(k.id)} onchange={(e) => act('counted', { month: app.month, categoryId: k.id, counted: e.currentTarget.checked })} />{k.name}</label>
              {/each}
            </fieldset>
            <p class="muted small">Ce choix vaut pour {monthName(app.month)} et sera repris les mois suivants.</p>
          {/if}
        </section>

        {#if v.transfers.length}
          <section class="card">
            <div class="head"><h2>Virements notés</h2></div>
            {#each v.transfers as t (t.id)}
              <div class="line">
                <span class="grow">{name(t.from)} à {name(3 - t.from)} <span class="muted small">le {day(t.date)}</span></span>
                <b class="num">{euros(t.amount)}</b>
                {#if !locked}<button type="button" class="icon-btn" aria-label="Retirer ce virement" title="Retirer" onclick={() => removeTransfer(t)}><Icon name="trash" size={16} /></button>{/if}
              </div>
            {/each}
          </section>
        {/if}

        {#if v.due.length}
          <section class="card">
            <div class="head"><h2>Reste à régler sur d'autres mois</h2></div>
            {#each v.due as d (d.month)}
              <div class="line">
                <button type="button" class="link grow left" onclick={() => go(d.month)}>{cap(monthName(d.month))}</button>
                <span class="small">{name(d.remaining > 0 ? 2 : 1)} doit</span><b class="num">{euros(Math.abs(d.remaining))}</b>
              </div>
            {/each}
          </section>
        {/if}
      </div>
    </div>
    {#if common.some((o) => category(o.categoryId)?.archived)}<p class="muted small">Certaines catégories de ce mois sont masquées dans les réglages.</p>{/if}
  {/if}
</main>

<style>
  .verdict { display: flex; flex-wrap: wrap; align-items: center; gap: 12px 22px; margin-top: 22px; }
  .big { font-family: var(--display); font-size: clamp(27px, 3.4vw, 40px); font-weight: 700; line-height: 1.12; letter-spacing: -0.02em; max-width: none; }
  .why { margin-top: 14px; }
  ol { margin: 12px 0 0; padding-left: 20px; display: grid; gap: 7px; max-width: 86ch; }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) 350px; gap: 18px; align-items: start; }
  @media (max-width: 1080px) { .cols { grid-template-columns: minmax(0, 1fr); } }
  .who + .who { margin-top: 14px; padding-top: 12px; border-top: 1px solid var(--line); }
  .line { display: flex; align-items: center; gap: 9px; min-height: 34px; }
  .line small { display: block; font-size: 13px; color: var(--ink2); }
  .out { color: var(--ink2); }
  .plain { border: 0; background: none; padding: 0; text-align: left; }
  .plain:hover { text-decoration: underline; text-underline-offset: 3px; }
  .left { text-align: left; }
  fieldset { display: flex; flex-wrap: wrap; gap: 6px 16px; margin: 16px 0 8px; padding: 12px 0 0; border: 0; border-top: 1px solid var(--line); }
  legend { float: left; width: 100%; padding: 0; font-weight: 600; font-size: 14px; }
  label { display: inline-flex; align-items: center; gap: 7px; font-size: 14px; }
  input { width: 17px; height: 17px; accent-color: var(--accent); }
</style>
