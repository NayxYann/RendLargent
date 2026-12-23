<script lang="ts">
  // Section des réglages : ce qui n'appartient qu'à la personne connectée.
  import { api } from '../lib/api'
  import { of } from '../lib/format'
  import { act, app, fieldsOf, name, reload, toast } from '../lib/state.svelte'
  import Avatar from '../parts/Avatar.svelte'
  import Field from '../parts/Field.svelte'
  import Icon from '../parts/Icon.svelte'
  import Toggle from '../parts/Toggle.svelte'

  const me = $derived(app.boot!.people.find((p) => p.id === app.boot!.session)!)
  const other = $derived(name(3 - me.id))
  let editing = $state(false)
  let current = $state('')
  let fresh = $state('')
  let again = $state('')
  let errors = $state<Record<string, string>>({})
  let rescue = $state('')
  let busy = $state(false)

  async function save(remove = false) {
    errors = {}
    if (!remove && fresh !== again) return void (errors = { again: 'Les deux saisies sont différentes.' })
    if (busy) return
    busy = true
    try {
      const code = await api<string | null>('password', { password: current, new: remove ? '' : fresh })
      rescue = code ?? ''
      editing = false
      current = fresh = again = ''
      await reload()
      toast(remove ? 'Mot de passe retiré.' : 'Mot de passe enregistré.')
    } catch (e) {
      errors = fieldsOf(e)
    } finally {
      busy = false
    }
  }
</script>

<section class="card stack">
  <h2 class="row"><Avatar person={me.id} size={30} />Session {of(me.name)}</h2>
  <Toggle checked={me.private} onchange={(v) => act('private', { value: v })} label="Garder mon budget personnel pour moi"
    hint={app.boot!.share ? `${other} ne verra plus vos dépenses, revenus et épargne personnels, même sur son ordinateur. Le budget couple reste complet.` : `${other} ne pourra pas le consulter dans sa session. Le budget couple reste complet.`} />
  {#if me.private && !me.protected && !app.boot!.share}
    <p class="note warn"><Icon name="alert" /><span>Sans mot de passe, {other} peut encore ouvrir votre session.</span></p>
  {/if}
  {#if rescue}
    <div class="rescue" role="status">
      <b>Votre code de secours</b><code class="num">{rescue}</code>
      <span class="small">Notez-le ailleurs que sur cet ordinateur. Il est le seul moyen d'ouvrir votre session si vous oubliez le mot de passe, et il ne sera plus affiché.</span>
      <button type="button" class="btn small" onclick={() => (rescue = '')}>Je l'ai noté</button>
    </div>
  {/if}
  {#if editing}
    <form class="stack" onsubmit={(e) => { e.preventDefault(); save() }}>
      {#if me.protected}<Field label="Mot de passe actuel" error={errors.password}><input class="input" type="password" autocomplete="off" bind:value={current} /></Field>{/if}
      <Field label="Nouveau mot de passe" error={errors.new} hint="Quatre caractères au moins."><input class="input" type="password" autocomplete="new-password" bind:value={fresh} /></Field>
      <Field label="Le même, encore une fois" error={errors.again}><input class="input" type="password" autocomplete="new-password" bind:value={again} /></Field>
      {#if errors._}<p class="bad small" role="alert">{errors._}</p>{/if}
      <div class="row wrap"><button class="btn main" disabled={busy}>Enregistrer</button><button type="button" class="btn" onclick={() => (editing = false)}>Annuler</button>
        {#if me.protected}<button type="button" class="btn danger" onclick={() => save(true)}>Retirer le mot de passe</button>{/if}</div>
    </form>
  {:else}
    <div class="row wrap"><button type="button" class="btn" onclick={() => { editing = true; errors = {} }}><Icon name="lock" />{me.protected ? 'Changer ou retirer le mot de passe' : 'Mettre un mot de passe'}</button></div>
  {/if}
  <p class="muted small">Le mot de passe protège l'ouverture de la session dans RendLargent. Il ne chiffre pas le fichier de données : pour cela, gardez aussi un mot de passe Windows.</p>
</section>

<style>
  .rescue { display: grid; gap: 7px; justify-items: start; padding: 14px 16px; border-radius: 12px; background: var(--warn-soft); }
  code { font-size: 19px; font-weight: 650; letter-spacing: 0.05em; user-select: text; }
</style>
