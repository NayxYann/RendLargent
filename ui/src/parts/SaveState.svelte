<script lang="ts">
  // Tout est enregistré sur l'ordinateur à chaque saisie. Ce bouton ne concerne
  // que l'envoi au dossier partagé, quand il y en a un.
  import { ago } from '../lib/format'
  import { app, send } from '../lib/state.svelte'
  import Icon from './Icon.svelte'
  const s = $derived(app.boot!.share)
  const state = $derived(!s ? 'local' : s.sending && !s.error ? 'envoi' : s.unsent || s.sending ? 'attente' : 'fait')
  const last = $derived(s?.sentAt ? `Dernier envoi ${ago(s.sentAt, app.boot!.today)}.` : '')
</script>

{#if state === 'attente'}
  <button type="button" class="send" title="Des modifications ne sont pas encore dans le dossier partagé. Elles partiront aussi à la fermeture. (Ctrl + S)" onclick={send}><Icon name="send" size={17} /><span>Envoyer</span></button>
{:else if state === 'envoi'}
  <span class="quiet" role="status"><Icon name="send" size={17} />Envoi…</span>
{:else}
  <span class="quiet" title={state === 'local' ? 'Chaque saisie est enregistrée aussitôt sur cet ordinateur.' : `Tout est dans le dossier partagé. ${last}`}><Icon name="check" size={17} /><span>{state === 'local' ? 'Enregistré' : 'À jour'}</span></span>
{/if}

<style>
  .send, .quiet { display: inline-flex; align-items: center; gap: 7px; height: 34px; margin-bottom: 9px; padding: 0 12px; border-radius: 9px; font-size: 14px; font-weight: 600; white-space: nowrap; }
  .send { border: 0; background: var(--switch); color: #fff; }
  .send:hover { filter: brightness(1.1); }
  @media (max-width: 1060px) { .quiet span:last-child { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); } }
  .quiet { padding: 0 6px; color: var(--ink2); }
</style>
