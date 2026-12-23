<script lang="ts">
  // « Qui êtes-vous ? » : au démarrage si un mot de passe existe, ou après « Changer de session ».
  import { tick } from 'svelte'
  import { api } from '../lib/api'
  import { app, fieldsOf, focus, reload } from '../lib/state.svelte'
  import Avatar from '../parts/Avatar.svelte'
  import Field from '../parts/Field.svelte'

  // La personne attendue est déjà choisie : il ne reste qu'à taper le mot de passe.
  const likely = app.wanted || app.boot!.settings.me
  let who = $state(app.boot!.people.find((p) => p.id === likely)?.protected ? likely : 0)
  let password = $state('')
  let field = $state<HTMLInputElement>()
  let error = $state('')
  let forgot = $state(false)
  let busy = $state(false)
  const people = $derived(app.boot!.people)
  const person = $derived(people.find((p) => p.id === who))

  function pick(id: number) {
    who = id
    password = error = ''
    forgot = false
    if (!people.find((p) => p.id === id)?.protected) enter()
    else tick().then(() => field?.focus())
  }
  async function enter() {
    if (busy) return
    busy = true
    try {
      await api(forgot ? 'recover' : 'login', { person: who, password })
      app.wanted = 0
      await reload()
    } catch (e) {
      const f = fieldsOf(e)
      error = f.password ?? Object.values(f)[0]
    } finally {
      busy = false
    }
  }
</script>

<div class="page">
  <section>
    <p class="brand">RendLargent</p>
    <h1>Qui êtes-vous ?</h1>
    <div class="cards">
      {#each people as p (p.id)}
        <button type="button" class="who" aria-pressed={who === p.id} onclick={() => pick(p.id)}><Avatar person={p.id} size={84} />{p.name}</button>
      {/each}
    </div>
    {#if person?.protected}
      <form class="card" onsubmit={(e) => { e.preventDefault(); enter() }}>
        {#key `${who}${forgot}`}
          <Field label={forgot ? 'Code de secours' : `Mot de passe de ${person.name}`} {error} hint={forgot ? 'Donné quand le mot de passe a été créé. Il le supprimera.' : ''}>
            <input class="input" type={forgot ? 'text' : 'password'} autocomplete="off" bind:this={field} {@attach focus} aria-invalid={!!error} bind:value={password} />
          </Field>
        {/key}
        <div class="row">
          <button type="button" class="link small grow" onclick={() => { forgot = !forgot; password = error = '' }}>{forgot ? 'Revenir au mot de passe' : 'Mot de passe oublié ?'}</button>
          <button class="btn main" disabled={busy}>Ouvrir</button>
        </div>
      </form>
    {/if}
  </section>
</div>

<style>
  .page { min-height: 100%; display: grid; place-items: center; padding: 30px; background: var(--couple); color: #fff; overflow: auto; }
  section { display: grid; gap: 22px; justify-items: center; width: min(560px, 100%); }
  .brand { font-family: var(--display); font-weight: 750; font-size: 18px; }
  h1 { font-size: 34px; }
  .cards { display: flex; gap: 18px; }
  .who { display: grid; gap: 14px; justify-items: center; width: 190px; padding: 26px 16px 20px; border: 2px solid rgb(255 255 255 / 0.25); border-radius: 22px; background: rgb(255 255 255 / 0.08); color: #fff; font-family: var(--display); font-size: 21px; font-weight: 650; }
  .who:hover { background: rgb(255 255 255 / 0.17); }
  .who[aria-pressed='true'] { border-color: #fff; background: rgb(255 255 255 / 0.17); }
  .who:focus-visible { outline-color: #fff; }
  form { display: grid; gap: 14px; width: min(400px, 100%); color: var(--ink); }
  .link { text-align: left; }
</style>
