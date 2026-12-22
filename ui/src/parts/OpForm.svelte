<script lang="ts">
  import { untrack } from 'svelte'
  import { euros, input, lastDay, monthName } from '../lib/format'
  import { app, categoriesOf, familyOf, fieldsOf, guard, isMe, name, reload, toast, write } from '../lib/state.svelte'
  import { api } from '../lib/api'
  import type { Category, Kind, Op } from '../lib/types'
  import Field from './Field.svelte'
  import Modal from './Modal.svelte'
  import Segmented from './Segmented.svelte'
  import Toggle from './Toggle.svelte'

  let { op, kind, month, person }: { op?: Op; kind: Kind; month: string; person: number } = $props()

  const income = $derived(kind === 'revenu' || kind === 'revenu_perso')
  const family = $derived(familyOf(kind))
  const today = app.boot!.today
  const init = untrack(() => ({
    amount: op ? input(op.amount) : '',
    name: op?.name ?? '',
    categoryId: op?.categoryId ?? 0,
    date: op?.date ?? (today.startsWith(month) ? today : `${month}-01`),
    person: op?.person ?? person,
    recurring: op?.recurring ?? kind === 'revenu',
    inPersonal: op?.inPersonal ?? true,
    note: op?.note ?? '',
  }))
  let f = $state(init)
  let creating = $state(false)
  let newName = $state('')
  let errors = $state<Record<string, string>>({})
  let busy = $state(false)
  let known = $state<Op[]>([])
  let amountEl = $state<HTMLInputElement>()

  // Noms déjà utilisés : proposés à la frappe, avec leur catégorie.
  $effect(() => {
    guard(async () => { known = await api<Op[]>('search', { kind }) })
  })
  $effect(() => { amountEl?.focus(); if (untrack(() => !!op)) amountEl?.select() })
  const suggestions = $derived([...new Map(known.map((o) => [o.name, o])).values()].slice(0, 60))
  const cats = $derived(categoriesOf(family, op?.categoryId))

  function named() {
    const k = known.find((o) => o.name.toLowerCase() === f.name.trim().toLowerCase())
    if (k && !f.categoryId && cats.some((c) => c.id === k.categoryId)) f.categoryId = k.categoryId
  }

  async function save(again: boolean) {
    if (busy) return
    busy = true
    errors = {}
    try {
      if (creating) {
        try {
          const c = await api<Category>('category_save', { kind: family, name: newName })
          await reload()
          f.categoryId = c.id
          creating = false
          newName = ''
        } catch (e) {
          errors = { categoryId: fieldsOf(e).name ?? fieldsOf(e)._ }
          return
        }
      }
      const saved = await write<Op>('op_save', { ...$state.snapshot(f), id: op?.id, month, kind })
      toast(op ? `« ${saved.name} » modifié.` : `« ${saved.name} » ajouté : ${euros(saved.amount)}.`)
      if (!again) return void (app.modal = null)
      f = { ...f, amount: '', name: '', note: '', categoryId: 0, recurring: kind === 'revenu' }
      amountEl?.focus()
    } catch (e) {
      errors = fieldsOf(e)
    } finally {
      busy = false
    }
  }
  const title = $derived(
    op ? `Modifier « ${op.name} »`
      : { revenu: 'Ajouter un revenu', revenu_perso: 'Ajouter un revenu personnel', commune: 'Ajouter une dépense commune', personnelle: 'Ajouter une dépense personnelle' }[kind],
  )
</script>

<Modal {title} onclose={() => (app.modal = null)}>
  <form class="stack" onsubmit={(e) => { e.preventDefault(); save(false) }}>
    <div class="two">
      <Field label="Montant" error={errors.amount}>
        <span class="euro"><input bind:this={amountEl} class="input num big" inputmode="decimal" autocomplete="off" placeholder="0,00" aria-invalid={!!errors.amount} bind:value={f.amount} /><b>€</b></span>
      </Field>
      <Field label={income ? 'Date de versement' : 'Date de paiement'} error={errors.date}>
        <input class="input" type="date" min="{month}-01" max={lastDay(month)} aria-invalid={!!errors.date} bind:value={f.date} />
      </Field>
    </div>
    <div class="two">
      <Field label="Nom" error={errors.name} hint="Facultatif : sinon, celui de la catégorie.">
        <input class="input" list="noms" autocomplete="off" maxlength="80" bind:value={f.name} onchange={named} />
        <datalist id="noms">{#each suggestions as s (s.id)}<option value={s.name}></option>{/each}</datalist>
      </Field>
      <Field label="Catégorie" error={errors.categoryId}>
        {#if creating}
          <!-- svelte-ignore a11y_autofocus -->
          <input class="input" autofocus maxlength="40" placeholder="Nom de la nouvelle catégorie" aria-invalid={!!errors.categoryId} bind:value={newName} />
          <button type="button" class="link small" onclick={() => (creating = false)}>Choisir dans la liste</button>
        {:else}
          <select class="input" aria-invalid={!!errors.categoryId} value={f.categoryId}
            onchange={(e) => { const v = +e.currentTarget.value; if (v < 0) { creating = true; f.categoryId = 0 } else f.categoryId = v }}>
            <option value={0} disabled>Choisir…</option>
            {#each cats as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
            <option value={-1}>Nouvelle catégorie…</option>
          </select>
        {/if}
      </Field>
    </div>

    {#if kind === 'commune' || kind === 'revenu'}
      <div class="line">
        <span class="label">{kind === 'commune' ? 'Payé par' : 'Reçu par'}</span>
        <Segmented label={kind === 'commune' ? 'Payé par' : 'Reçu par'} value={f.person} onchange={(v) => (f.person = v)}
          options={[1, 2].map((p) => ({ value: p, label: name(p), color: `var(--p${p})` }))} />
        {#if kind === 'commune'}<span class="muted small">La personne dont le compte est débité.</span>{/if}
      </div>
    {/if}
    {#if errors.person}<p class="bad small" role="alert">{errors.person}</p>{/if}

    <Toggle checked={f.recurring} label="Revient chaque mois" onchange={(v) => (f.recurring = v)}
      hint="Reprise automatiquement le mois suivant, avec le dernier montant. Vous pourrez le corriger." />
    {#if kind === 'revenu'}
      <Toggle checked={f.inPersonal} label="Compter aussi dans le budget personnel de {name(f.person)}" onchange={(v) => (f.inPersonal = v)}
        hint="Évite de saisir deux fois le même revenu." />
    {/if}
    <Field label="Note" error={errors.note}>
      <input class="input" maxlength="300" placeholder="Facultatif" bind:value={f.note} />
    </Field>

    {#if errors._}<p class="bad" role="alert">{errors._}</p>{/if}
    <div class="row wrap end">
      <span class="muted small grow">{monthName(month)}{kind === 'personnelle' || kind === 'revenu_perso' ? (isMe(f.person) ? '' : `, budget de ${name(f.person)}`) : ''}</span>
      {#if !op}<button type="button" class="btn" disabled={busy} onclick={() => save(true)}>Ajouter et continuer</button>{/if}
      <button class="btn main" disabled={busy}>{op ? 'Enregistrer' : 'Ajouter'}</button>
    </div>
  </form>
</Modal>

<style>
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .euro { position: relative; display: block; }
  .euro b { position: absolute; right: 13px; top: 9px; color: var(--ink2); }
  .big { font-size: 18px; font-weight: 650; padding-right: 32px; }
  .line { display: grid; gap: 6px; justify-items: start; }
  .label { font-weight: 600; font-size: 14px; }
  .end { justify-content: flex-end; }
</style>
