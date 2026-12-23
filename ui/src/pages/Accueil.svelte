<script lang="ts">
  // Premier démarrage : trois étapes, toutes modifiables ensuite.
  import { api, native, inApp } from '../lib/api'
  import { euros, monthName } from '../lib/format'
  import { app, fieldsOf, guard, reload, saveSettings, toast } from '../lib/state.svelte'
  import type { CategoryKind, Kind, Op } from '../lib/types'
  import { colorOf } from '../lib/people'
  import ColorPick from '../parts/ColorPick.svelte'
  import Field from '../parts/Field.svelte'
  import JoinForm from '../parts/JoinForm.svelte'
  import Segmented from '../parts/Segmented.svelte'
  import Toggle from '../parts/Toggle.svelte'

  let step = $state(0)
  let people = $state([{ name: '', color: 'bleu' }, { name: '', color: 'orange' }])
  let me = $state(1)
  let autoUpdate = $state(true)
  let errors = $state<Record<string, string>>({})
  let busy = $state(false)

  interface Line { kind: Kind; cat: string; amount: string; person: number; error?: string }
  let incomes = $state<Line[]>([
    { kind: 'revenu', cat: 'Salaire', amount: '', person: 1 },
    { kind: 'revenu', cat: 'Salaire', amount: '', person: 2 },
    { kind: 'revenu', cat: 'APL', amount: '', person: 1 },
    { kind: 'revenu', cat: "Prime d'activité", amount: '', person: 1 },
  ])
  let common = $state<Line[]>(['Loyer', 'Électricité', 'Gaz', 'Eau', 'Internet', 'Assurances', 'Abonnements communs'].map((cat) => ({ kind: 'commune' as Kind, cat, amount: '', person: 1 })))
  const who = $derived([1, 2].map((p) => ({ value: p, label: people[p - 1].name.trim() || `Personne ${p}`, color: colorOf(people[p - 1].color).clair.main })))
  const month = $derived(app.boot!.currentMonth)

  async function first() {
    try {
      await api('people', { people: $state.snapshot(people) })
      await api('login', { person: me })
      await saveSettings({ autoUpdate })
      app.who = me
      errors = {}
      step = 1
    } catch (e) {
      errors = fieldsOf(e)
    }
  }
  async function lines(list: Line[], then: () => unknown) {
    busy = true
    let ok = true
    for (const l of list) {
      if (!l.amount.trim()) continue
      const family = (l.kind === 'commune' ? 'commune' : 'revenu') as CategoryKind
      const categoryId = app.boot!.categories.find((c) => c.kind === family && c.name === l.cat)?.id
      try {
        await api<Op>('op_save', { month, kind: l.kind, categoryId, name: l.cat, amount: l.amount, date: `${month}-01`, person: l.person, recurring: true })
        l.amount = ''
        l.error = ''
      } catch (e) {
        l.error = Object.values(fieldsOf(e))[0]
        ok = false
      }
    }
    await guard(reload)
    busy = false
    if (ok) then()
  }
  const finish = () => guard(async () => {
    await saveSettings({ ready: true })
    toast('Tout est prêt. Vous pouvez modifier chaque montant en cliquant dessus.')
  })
  const restore = () => guard(async () => { if (await native<boolean>('backup_restore')) { app.month = ''; await reload() } })
  const v = $derived(app.view?.couple)
</script>

{#snippet rows(list: Line[], verb: string)}
  {#each list as l, i (i)}
    <div class="line">
      <span class="grow">{l.cat}</span>
      <Segmented label="{verb} : {l.cat}" value={l.person} options={who} onchange={(p) => (l.person = p)} />
      <span class="euro"><input class="input num" inputmode="decimal" placeholder="0,00" aria-label="Montant : {l.cat}" aria-invalid={!!l.error} bind:value={l.amount} /><b>€</b></span>
      {#if l.error}<span class="bad small error" role="alert">{l.error}</span>{/if}
    </div>
  {/each}
{/snippet}

<div class="page">
  <section class="card">
    <p class="brand">RendLargent</p>
    {#if step === 0}
      <form class="stack" onsubmit={(e) => { e.preventDefault(); first() }}>
        <h1>Qui partage ce budget ?</h1>
        <div class="two">
          <!-- svelte-ignore a11y_autofocus -->
          <Field label="Prénom de la personne 1" error={errors.name1}><input class="input" autofocus maxlength="30" bind:value={people[0].name} /></Field>
          <Field label="Prénom de la personne 2" error={errors.name2}><input class="input" maxlength="30" bind:value={people[1].name} /></Field>
          {#each people as p, i (i)}<ColorPick label="Couleur de la personne {i + 1}" value={p.color} taken={people[1 - i].color} onchange={(c) => (p.color = c)} />{/each}
        </div>
        <div class="field"><b class="small">Qui utilise cet ordinateur ?</b><Segmented label="Qui utilise cet ordinateur ?" value={me} options={who} onchange={(p) => (me = p)} /></div>
        <Toggle checked={autoUpdate} onchange={(x) => (autoUpdate = x)} label="Vérifier les mises à jour au démarrage" hint="Lit la liste des versions sur GitHub. Vos données, elles, ne quittent jamais cet ordinateur." />
        <div class="row end"><span class="grow row wrap"><button type="button" class="link small" onclick={() => (step = 9)}>Rejoindre un budget partagé</button>{#if inApp}<button type="button" class="link small" onclick={restore}>J'ai déjà une sauvegarde</button>{/if}</span><button class="btn main">Continuer</button></div>
      </form>
    {:else if step === 9}
      <div class="stack">
        <h1>Rejoindre un budget partagé</h1>
        <p class="muted">Le partage se crée d'abord sur l'autre ordinateur : Réglages, « Partage entre deux ordinateurs ».</p>
        <JoinForm />
        <button type="button" class="link small left" onclick={() => (step = 0)}>Revenir</button>
      </div>
    {:else if step === 1}
      <div class="stack">
        <h1>Vos revenus de {monthName(month)}</h1>
        <p class="muted">Ils servent à répartir les dépenses communes. Laissez vide ce qui ne vous concerne pas : tout se complète plus tard.</p>
        <div>{@render rows(incomes, 'Reçu par')}</div>
        <div class="row end"><button type="button" class="btn main" disabled={busy} onclick={() => lines(incomes, () => (step = 2))}>Continuer</button></div>
      </div>
    {:else}
      <div class="stack">
        <h1>Vos dépenses communes habituelles</h1>
        <p class="muted">Indiquez le montant et la personne dont le compte est débité. Elles reviendront chaque mois toutes seules.</p>
        <div>{@render rows(common, 'Payé par')}</div>
        <div class="row end">{#if v && v.counted[0] + v.counted[1]}<span class="muted small grow">Revenus enregistrés : {euros(v.counted[0] + v.counted[1])}</span>{/if}<button type="button" class="btn main" disabled={busy} onclick={() => lines(common, finish)}>Terminer</button></div>
      </div>
    {/if}
  </section>
</div>

<style>
  .page { min-height: 100%; display: grid; place-items: center; padding: 30px; background: var(--couple); overflow: auto; }
  section { width: min(720px, 100%); padding: 30px 34px; }
  .brand { font-family: var(--display); font-weight: 750; font-size: 18px; margin-bottom: 18px; }
  h1 { font-size: 29px; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .field { display: grid; gap: 6px; justify-items: start; }
  .end { justify-content: flex-end; }
  .left { justify-self: start; }
  .line { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 14px; padding: 8px 0; border-bottom: 1px solid var(--line); }
  .euro { position: relative; width: 130px; }
  .euro input { text-align: right; padding-right: 30px; }
  .euro b { position: absolute; right: 12px; top: 9px; color: var(--ink2); }
  .error { width: 100%; text-align: right; }
</style>
