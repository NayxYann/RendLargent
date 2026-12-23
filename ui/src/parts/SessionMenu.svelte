<script lang="ts">
  import { api } from '../lib/api'
  import { app, guard, name, reload, show } from '../lib/state.svelte'
  import { of } from '../lib/format'
  import Avatar from './Avatar.svelte'
  let open = $state(false)
  const me = $derived(app.boot!.session!)
  const other = $derived(app.boot!.people.find((p) => p.id !== me)!)
  const leave = () => guard(async () => { app.wanted = 0; await api('logout'); await reload() })
  const swap = () => guard(async () => {
    app.wanted = other.id
    if (other.protected) await api('logout')
    else await api('login', { person: other.id })
    await reload()
  })
</script>

<svelte:window onclick={(e) => { if (open && !(e.target as Element).closest('.session')) open = false }} onkeydown={(e) => { if (e.key === 'Escape') open = false }} />

<div class="session">
  <button type="button" class="me" aria-expanded={open} aria-label="Session {of(name(me))}" title="Session {of(name(me))}" onclick={() => (open = !open)}><Avatar person={me} size={32} /></button>
  {#if open}
    <div class="menu">
      <p><Avatar person={me} size={38} /><b>{name(me)}</b></p>
      <button type="button" onclick={() => { open = false; show('reglages', { section: 'profils' }) }}>Profil et mot de passe</button>
      <button type="button" onclick={() => { open = false; swap() }}>Passer à {other.name}</button>
      <button type="button" onclick={() => { open = false; leave() }}>Fermer la session</button>
    </div>
  {/if}
</div>

<style>
  .session { position: relative; margin: 0 4px 9px 6px; }
  .me { display: block; padding: 2px; border: 0; border-radius: 50%; background: none; }
  .me:hover { background: var(--line); }
  .menu { position: absolute; right: 0; top: calc(100% + 8px); z-index: 30; display: grid; width: 236px; padding: 8px; border-radius: 14px; background: var(--card); border: 1px solid var(--line); box-shadow: 0 24px 60px -18px rgb(0 0 0 / 0.55); }
  .menu p { display: flex; align-items: center; gap: 11px; padding: 6px 8px 10px; font-family: var(--display); font-size: 17px; }
  .menu button { padding: 9px 10px; border: 0; border-radius: 9px; background: none; text-align: left; font-weight: 600; }
  .menu button:hover { background: var(--soft); }
</style>
