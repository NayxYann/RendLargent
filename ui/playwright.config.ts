import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { defineConfig } from '@playwright/test'

// Parcours complets dans un navigateur, avec le vrai moteur Rust derrière.
const engine = 'cargo run -q -p rendlargent-core --example serveur -- --date 2026-12-22'
// Le « dossier iCloud » des deux ordinateurs de partage.spec.ts.
const folder = mkdtempSync(join(tmpdir(), 'rendlargent-'))

export default defineConfig({
  testDir: 'tests',
  workers: 1,
  timeout: 40_000,
  reporter: 'list',
  use: { baseURL: 'http://localhost:5178', channel: 'chrome', locale: 'fr-FR', viewport: { width: 1280, height: 860 } },
  webServer: [
    { command: engine, cwd: '..', port: 4178, timeout: 300_000 },
    { command: `${engine} --port 4181 --partage ${folder}`, cwd: '..', port: 4181, timeout: 300_000 },
    { command: `${engine} --port 4182 --partage ${folder}`, cwd: '..', port: 4182, timeout: 300_000 },
    { command: 'npx vite', port: 5178 },
  ],
})
