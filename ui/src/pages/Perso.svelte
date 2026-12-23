<script lang="ts">
  import { euros, monthName, of } from '../lib/format'
  import { app, hidden, isMe, name, show } from '../lib/state.svelte'
  import Amount from '../parts/Amount.svelte'
  import Avatar from '../parts/Avatar.svelte'
  import Band from '../parts/Band.svelte'
  import Icon from '../parts/Icon.svelte'
  import NotStarted from '../parts/NotStarted.svelte'
  import OpTable from '../parts/OpTable.svelte'
  import Segmented from '../parts/Segmented.svelte'
  import PersoCharts from './PersoCharts.svelte'

  const v = $derived(app.view!)
  const who = $derived(app.who)
  const me = $derived(isMe(who))
  const p = $derived(v.personal[who - 1])
  const locked = $derived(v.closed)
  const expenses = $derived(v.ops.filter((o) => o.kind === 'personnelle' && o.person === who))
  const own = $derived(v.ops.filter((o) => o.kind === 'revenu_perso' && o.person === who))
  const shared = $derived(v.ops.filter((o) => o.kind === 'revenu' && o.person === who))
  function add(kind: 'personnelle' | 'revenu_perso') {
    app.modal = { type: 'op', kind, month: app.month, person: who }
  }
  let why = $state(false)
</script>

<Band>
  {#snippet actions()}
    {#if v.exists && !hidden(who)}
      <Segmented onband label="Affichage" value={app.charts} onchange={(x) => (app.charts = x)} options={[{ value: false, label: 'Le mois' }, { value: true, label: 'Graphiques' }]} />
      {#if !locked}<button type="button" class="btn" title="Ctrl + N" onclick={() => add('personnelle')}><Icon name="add" />Ajouter une dépense</button>{/if}
    {/if}
  {/snippet}
  <div class="people" role="radiogroup" aria-label="Budget personnel de">
    {#each [1, 2] as n (n)}
      <button type="button" role="radio" aria-checked={who === n} onclick={() => (app.who = n)}><Avatar person={n} size={who === n ? 40 : 28} />{who === n ? `Budget ${of(name(n))}` : name(n)}</button>
    {/each}
  </div>
  {#if v.exists && !hidden(who)}
    <p class="big">
      {#if p.rest >= 0}{me ? `${name(who)}, il vous reste` : `Il reste à ${name(who)}`} <span class="num">{euros(p.rest)}</span>
      {:else}{me ? `${name(who)}, vous dépassez` : `${name(who)} dépasse`} de <span class="num">{euros(-p.rest)}</span>{/if}
    </p>
    <div class="sum" role="group" aria-label="Calcul du reste disponible">
      <div><b class="num">{euros(p.income)}</b><span>Revenus personnels</span></div>
      <i aria-label="moins">−</i>
      <div><b class="num">{euros(p.share)}</b><span>Participation aux dépenses communes</span></div>
      <i aria-label="moins">−</i>
      <div><b class="num">{euros(p.expenses)}</b><span>Dépenses personnelles</span></div>
      <i aria-label="égale">=</i>
      <div><b class="num">{euros(p.rest)}</b><span>Reste disponible</span></div>
    </div>
  {/if}
</Band>

<main>
  {#if hidden(who)}
    <section class="card empty"><Icon name="lock" size={28} /><p>{name(who)} garde son budget personnel privé. Le budget couple, lui, est complet : la participation de chacun y figure.</p></section>
  {:else if !v.exists}
    <NotStarted />
  {:else if app.charts}
    <PersoCharts />
  {:else}
    {#if v.couple.provisional && v.couple.total}
      <p class="note warn"><Icon name="alert" /><span>La participation est provisoire (moitié-moitié) : aucun revenu n'est retenu dans le budget couple de {monthName(app.month)}.</span></p>
    {/if}
    <div class="cols">
      <section class="card">
        <div class="head"><h2>Dépenses personnelles {of(name(who))}</h2></div>
        <OpTable ops={expenses} kind="personnelle" month={app.month} person={who} {locked} addLabel="Ajouter une dépense" emptyText="Téléphone, danse, sport… Ces dépenses ne changent rien au budget couple." />
      </section>
      <div class="stack">
        <section class="card">
          <div class="head"><h2>Revenus {of(name(who))}</h2><b class="num">{euros(p.income)}</b></div>
          {#each shared as o (o.id)}
            <div class={['line', { out: !o.inPersonal }]}>
              <span class="grow"><button type="button" class="plain" disabled={locked} onclick={() => (app.modal = { type: 'op', op: o, kind: 'revenu', month: app.month, person: who })}>{o.name}</button>
                <small>{o.inPersonal ? 'repris du budget couple' : 'non repris du budget couple'}</small></span>
              <Amount op={o} {locked} />
            </div>
          {/each}
          {#each own as o (o.id)}
            <div class="line">
              <span class="grow"><button type="button" class="plain" disabled={locked} onclick={() => (app.modal = { type: 'op', op: o, kind: 'revenu_perso', month: app.month, person: who })}>{o.name}</button><small>personnel seulement</small></span>
              <Amount op={o} {locked} />
            </div>
          {/each}
          {#if !shared.length && !own.length}<p class="muted small">Aucun revenu saisi pour ce mois.</p>{/if}
          {#if !locked}<button type="button" class="btn small more" onclick={() => add('revenu_perso')}><Icon name="add" size={16} />Ajouter un revenu personnel</button>
            <p class="muted small">Il ne comptera pas dans la répartition du couple.</p>{/if}
        </section>

        <section class="card">
          <h2>Et ce qui a déjà été payé ?</h2>
          <p class="top">
            {#if p.settlement > 0}{me ? 'Vous avez' : `${name(who)} a`} payé {euros(p.paidCommon)} de dépenses communes, pour une part de {euros(p.share)}. Les {euros(p.settlement)} avancés sont remboursés par {name(3 - who)} : seule la part compte ici.
            {:else if p.settlement < 0}{me ? 'Vous avez' : `${name(who)} a`} payé {euros(p.paidCommon)} de dépenses communes, pour une part de {euros(p.share)}. Les {euros(-p.settlement)} manquants sont à verser à {name(3 - who)} : ils sont déjà comptés dans la participation.
            {:else}{me ? 'Vous avez payé exactement votre part' : `${name(who)} a payé exactement sa part`} des dépenses communes. Rien n'est déduit deux fois.{/if}
          </p>
          <button type="button" class="link small" aria-expanded={why} onclick={() => (why = !why)}>{why ? 'Masquer la vérification' : 'Vérifier avec le compte bancaire'}</button>
          {#if why}
            <table>
              <tbody>
                <tr><td>Revenus reçus</td><td class="r num">{euros(p.income)}</td></tr>
                <tr><td>Dépenses communes sorties du compte</td><td class="r num">{euros(-p.paidCommon)}</td></tr>
                <tr><td>Dépenses personnelles</td><td class="r num">{euros(-p.expenses)}</td></tr>
                <tr><td>Régularisation {p.settlement < 0 ? 'à verser' : 'à recevoir'}</td><td class="r num">{euros(p.settlement)}</td></tr>
                <tr class="strong"><td>Une fois tout réglé</td><td class="r num">{euros(p.income - p.paidCommon - p.expenses + p.settlement)}</td></tr>
              </tbody>
            </table>
          {/if}
        </section>

        {#if app.boot!.settings.savings && p.saved}
          <section class="card">
            <h2>Épargne du mois</h2>
            <p class="top">{euros(p.saved)} mis de côté. Après épargne, il reste <b class="num">{euros(p.rest - p.saved)}</b>.</p>
            <button type="button" class="link small" onclick={() => show('epargne', { month: app.month })}>Voir les objectifs</button>
          </section>
        {/if}
      </div>
    </div>
  {/if}
</main>

<style>
  .people { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 16px; }
  .people button { display: inline-flex; align-items: center; gap: 10px; height: 40px; padding: 0 15px 0 7px; border: 1px solid rgb(255 255 255 / 0.4); border-radius: 999px; background: none; color: #fff; font-weight: 600; }
  .people button:hover { background: rgb(255 255 255 / 0.14); }
  .people [aria-checked='true'] { height: 54px; padding: 0 24px 0 8px; border-color: #fff; background: #fff; color: #1b2133; font-family: var(--display); font-size: 23px; font-weight: 700; letter-spacing: -0.01em; }
  .people [aria-checked='true']:hover { background: #fff; }
  .big { margin-top: 18px; font-family: var(--display); font-size: clamp(27px, 3.4vw, 40px); font-weight: 700; line-height: 1.12; letter-spacing: -0.02em; }
  .sum { display: flex; flex-wrap: wrap; align-items: baseline; gap: 6px 18px; margin-top: 14px; }
  .sum div { display: grid; }
  .sum b { font-size: 19px; }
  .sum span { font-size: 14px; color: rgb(255 255 255 / 0.85); }
  .sum i { font-style: normal; font-size: 20px; color: rgb(255 255 255 / 0.75); }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) 350px; gap: 18px; align-items: start; }
  @media (max-width: 1080px) { .cols { grid-template-columns: minmax(0, 1fr); } }
  .line { display: flex; align-items: center; gap: 9px; min-height: 44px; }
  .line small { display: block; font-size: 13px; color: var(--ink2); }
  .out :global(.num) { color: var(--ink2); text-decoration: line-through; }
  .plain { border: 0; background: none; padding: 0; text-align: left; opacity: 1; }
  .plain:hover:not(:disabled) { text-decoration: underline; text-underline-offset: 3px; }
  .more { margin: 10px 0 6px; }
  .top { margin: 8px 0; }
  .strong td { font-weight: 700; }
</style>
