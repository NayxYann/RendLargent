import { invoke } from '@tauri-apps/api/core'

export class ApiError extends Error {
  code: string
  fields: Record<string, string>
  constructor(e: { code?: string; message?: string; fields?: Record<string, string> }) {
    super(e.message ?? 'Une erreur est survenue.')
    this.code = e.code ?? 'technique'
    this.fields = e.fields ?? {}
  }
}

export const inApp = '__TAURI_INTERNALS__' in window

/** Une commande du moteur (crates/rendlargent-core/src/api.rs). */
export async function api<T = void>(cmd: string, args: unknown = {}): Promise<T> {
  if (inApp) {
    try {
      return await invoke<T>('api', { cmd, args })
    } catch (e) {
      throw new ApiError(typeof e === 'object' && e ? e : { message: String(e) })
    }
  }
  if (import.meta.env.DEV) {
    const r = await fetch(`/api/${cmd}`, { method: 'POST', body: JSON.stringify(args) })
    const body = await r.json()
    if (!r.ok) throw new ApiError(body)
    return body as T
  }
  throw new ApiError({ message: 'Moteur introuvable.' })
}

/** Une commande de l'application Windows (fichiers, mises à jour, désinstallation). */
export async function native<T = void>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!inApp) throw new ApiError({ message: "Disponible dans l'application installée." })
  try {
    return await invoke<T>(cmd, args)
  } catch (e) {
    throw new ApiError(typeof e === 'object' && e ? e : { message: String(e) })
  }
}
