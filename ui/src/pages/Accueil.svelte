<script lang="ts">
  // Premier démarrage : les prénoms, et c'est tout.
  import { api, native, inApp } from '../lib/api'
    import { app, fieldsOf, guard, reload, saveSettings } from '../lib/state.svelte'
  import { colorOf } from '../lib/people'
  import ColorPick from '../parts/ColorPick.svelte'
  import Field from '../parts/Field.svelte'
  import JoinForm from '../parts/JoinForm.svelte'
  import Segmented from '../parts/Segmented.svelte'
  import Toggle from '../parts/Toggle.svelte'

  let joining = $state(false)
  let people = $state([{ name: '', color: 'bleu' }, { name: '', color: 'orange' }])
  let me = $state(1)
  let autoUpdate = $state(true)
  let errors = $state<Record<string, string>>({})
  let busy = $state(false)

  const who = $derived([1, 2].map((p) => ({ value: p, label: people[p - 1].name.trim() || `Personne ${p}`, color: colorOf(people[p - 1].color).clair.main })))

  async function first() {
    if (busy) return
    busy = true
    try {
      await api('people', { people: $state.snapshot(people) })
      await api('login', { person: me })
      await saveSettings({ autoUpdate, ready: true })
    } catch (e) {
      errors = fieldsOf(e)
    } finally {
      busy = false
    }
  }
  const restore = () => guard(async () => { if (await native<boolean>('backup_restore')) { app.month = ''; await reload() } })
</script>

<div class="page">
  <section class="card">
    <p class="brand">RendLargent</p>
    {#if !joining}
      <form class="stack" onsubmit={(e) => { e.preventDefault(); first() }}>
        <h1>Qui partage ce budget ?</h1>
        <div class="two">
          <!-- svelte-ignore a11y_autofocus -->
          <Field label="Prénom de la personne 1" error={errors.name1}><input class="input" autofocus maxlength="30" bind:value={people[0].name} /></Field>
          <Field label="Prénom de la personne 2" error={errors.name2}><input class="input" maxlength="30" bind:value={people[1].name} /></Field>
          {#each people as p, i (i)}<ColorPick label="Couleur de la personne {i + 1}" value={p.color} taken={people[1 - i].color} onchange={(c) => (p.color = c)} />{/each}
        </div>
        <div class="field"><b class="small">Qui utilise cet ordinateur ?</b><Segmented label="Qui utilise cet ordinateur ?" value={me} options={who} onchange={(p) => (me = p)} /></div>
        <Toggle checked={autoUpdate} onchange={(x) => (autoUpdate = x)} label="Vérifier les mises à jour au démarrage" hint="Lit la liste des versions sur GitHub. Rien de votre budget n'est envoyé." />
        <div class="row end"><span class="grow row wrap"><button type="button" class="link small" onclick={() => (joining = true)}>Rejoindre un budget partagé</button>{#if inApp}<button type="button" class="link small" onclick={restore}>J'ai déjà une sauvegarde</button>{/if}</span><button class="btn main" disabled={busy}>Commencer</button></div>
      </form>
    {:else}
      <div class="stack">
        <h1>Rejoindre un budget partagé</h1>
        <p class="muted">Le partage se crée d'abord sur l'autre ordinateur : Réglages, « Partage entre deux ordinateurs ».</p>
        <JoinForm />
        <button type="button" class="link small left" onclick={() => (joining = false)}>Revenir</button>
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
</style>
