<script lang="ts">
  import { day, euros, input, longDate, monthName, ofMonth, sum } from '../lib/format'
  import { act, app, ask, guard, name, toast, write } from '../lib/state.svelte'
  import type { Goal, Saving } from '../lib/types'
  import TimeChart from '../charts/TimeChart.svelte'
  import Band from '../parts/Band.svelte'
  import Icon from '../parts/Icon.svelte'

  const s = $derived(app.boot!.settings)
  const v = $derived(app.view!)
  const visible = $derived(app.goals.filter((g) => g.owner === 0 || g.owner === s.me || s.partner))
  const goals = $derived(visible.filter((g) => !g.archived))
  const old = $derived(visible.filter((g) => g.archived))
  const people = $derived(s.partner ? [1, 2] : [s.me])
  const total = $derived(sum(goals.map((g) => g.saved)))
  const month = $derived(v.savings.filter((x) => visible.some((g) => g.id === x.goalId)))
  const locked = $derived(v.closed || !v.exists)
  const rows = $derived(app.history.slice(-12))
  const goalName = (id: number) => app.goals.find((g) => g.id === id)?.name ?? ''

  /** Effort mensuel pour tenir la date visée. */
  function pace(g: Goal) {
    if (!g.target || !g.deadline || g.saved >= g.target) return ''
    const t = app.boot!.today
    const n = (+g.deadline.slice(0, 4) - +t.slice(0, 4)) * 12 + +g.deadline.slice(5, 7) - +t.slice(5, 7)
    if (g.deadline < t) return `Date dépassée (${longDate(g.deadline)}).`
    return `Pour y être le ${longDate(g.deadline)} : ${euros(Math.ceil((g.target - g.saved) / Math.max(n, 1)))} par mois.`
  }
  const remove = (g: Goal) =>
    ask(`Retirer « ${g.name} » ?`, 'Un objectif qui a déjà servi est rangé : ses sommes restent dans l’historique et vous pourrez le reprendre.', [
      { label: 'Retirer', look: 'danger', run: () => act('goal_delete', { id: g.id }, 'Objectif retiré.') },
    ])
  const removeSaving = (x: Saving) =>
    guard(async () => {
      await write('saving_delete', { id: x.id })
      toast('Mouvement supprimé.', { undo: () => act('saving_add', { ...x, amount: input(Math.abs(x.amount)), withdraw: x.amount < 0 }) })
    })
</script>

<Band>
  {#snippet actions()}<button type="button" class="btn" onclick={() => (app.modal = { type: 'goal' })}><Icon name="add" />Nouvel objectif</button>{/snippet}
  <p class="big"><span class="num">{euros(total)}</span> de côté</p>
  <p class="sub">L'épargne est suivie à part : elle ne change ni la répartition du couple, ni le reste disponible.</p>
</Band>

<main>
  {#if !goals.length}
    <section class="card empty">
      <p>Créez un premier objectif, commun ou personnel, puis notez ce que vous mettez de côté chaque mois.</p>
      <button type="button" class="btn main" onclick={() => (app.modal = { type: 'goal' })}>Créer un objectif</button>
    </section>
  {/if}
  <div class="goals">
    {#each goals as g (g.id)}
      {const done = $derived(g.target ? Math.min(g.saved / g.target, 1) : 0)}
      <section class="card">
        <div class="row">
          <div class="grow"><h2>{g.name}</h2><span class="muted small">{g.owner ? `Personnel, ${name(g.owner)}` : 'Commun'}</span></div>
          <button type="button" class="icon-btn" aria-label="Modifier {g.name}" title="Modifier" onclick={() => (app.modal = { type: 'goal', goal: g })}><Icon name="edit" size={16} /></button>
          <button type="button" class="icon-btn" aria-label="Retirer {g.name}" title="Retirer" onclick={() => remove(g)}><Icon name="trash" size={16} /></button>
        </div>
        <p class="amount"><b class="num">{euros(g.saved)}</b>{#if g.target}<span class="muted">&nbsp;sur {euros(g.target)}</span>{/if}</p>
        {#if g.target}
          <div class="meter" role="progressbar" aria-valuenow={Math.round(done * 100)} aria-valuemin="0" aria-valuemax="100" aria-label="Progression de {g.name}"><span style:width="{done * 100}%"></span></div>
          <p class="small">{done >= 1 ? 'Objectif atteint.' : `${Math.floor(done * 100)} % atteints, il manque ${euros(g.target - g.saved)}. ${pace(g)}`}</p>
        {/if}
        {#if g.owner === 0 && (g.byPerson[0] || g.byPerson[1])}
          <p class="small muted">{name(1)} {euros(g.byPerson[0])}, {name(2)} {euros(g.byPerson[1])}{g.initial ? `, au départ ${euros(g.initial)}` : ''}</p>
        {/if}
        {#if !locked}
          <div class="row wrap">
            <button type="button" class="btn small" onclick={() => (app.modal = { type: 'saving', goal: g, withdraw: false })}><Icon name="add" size={16} />Mettre de côté</button>
            {#if g.saved > 0}<button type="button" class="btn small" onclick={() => (app.modal = { type: 'saving', goal: g, withdraw: true })}>Reprendre</button>{/if}
          </div>
        {/if}
      </section>
    {/each}
  </div>
  {#if goals.length || old.length}
    <div class="two">
      <section class="card">
        <div class="head"><h2>Mouvements {ofMonth(app.month)}</h2></div>
        {#each month as x (x.id)}
          <div class="line">
            <span class="muted date">{day(x.date)}</span>
            <span class="grow">{goalName(x.goalId)} <span class="muted small">par {name(x.person)}</span></span>
            <b class="num">{euros(x.amount)}</b>
            {#if !locked}<button type="button" class="icon-btn" aria-label="Supprimer" title="Supprimer" onclick={() => removeSaving(x)}><Icon name="trash" size={16} /></button>{/if}
          </div>
        {:else}<p class="empty">Rien de mis de côté en {monthName(app.month)}.</p>{/each}
      </section>
      <section class="card">
        <div class="head"><h2>Mis de côté chaque mois</h2></div>
        <TimeChart kind="barres" months={rows.map((r) => r.month)} current={app.month} height={200}
          series={people.map((p) => ({ name: name(p), color: `var(--p${p})`, values: rows.map((r) => r.personal[p - 1].saved) }))} />
      </section>
    </div>
  {/if}
  {#if old.length}
    <section class="card">
      <div class="head"><h2>Objectifs rangés</h2></div>
      {#each old as g (g.id)}<div class="line"><span class="grow">{g.name}</span><span class="num">{euros(g.saved)}</span><button type="button" class="btn small" onclick={() => act('goal_unarchive', { id: g.id })}>Reprendre cet objectif</button></div>{/each}
    </section>
  {/if}
</main>

<style>
  .big { margin-top: 22px; font-family: var(--display); font-size: clamp(27px, 3.4vw, 40px); font-weight: 700; line-height: 1.12; letter-spacing: -0.02em; }
  .sub { margin-top: 7px; color: rgb(255 255 255 / 0.86); }
  .goals { display: grid; grid-template-columns: repeat(auto-fill, minmax(330px, 1fr)); gap: 18px; }
  .goals section { display: grid; gap: 10px; align-content: start; }
  .amount b { font-size: 26px; }
  .meter { height: 10px; border-radius: 5px; background: color-mix(in srgb, var(--c3) 24%, var(--card)); overflow: hidden; }
  .meter span { display: block; height: 100%; border-radius: 5px; background: var(--c3); transition: width 0.35s; }
  .two { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(440px, 100%), 1fr)); gap: 18px; align-items: start; }
  .line { display: flex; align-items: center; gap: 10px; min-height: 38px; }
  .date { width: 62px; }
</style>
