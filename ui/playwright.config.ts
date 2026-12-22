import { defineConfig } from '@playwright/test'

// Parcours complets dans un navigateur, avec le vrai moteur Rust derrière.
export default defineConfig({
  testDir: 'tests',
  workers: 1,
  timeout: 40_000,
  reporter: 'list',
  use: { baseURL: 'http://localhost:5178', channel: 'chrome', locale: 'fr-FR', viewport: { width: 1280, height: 860 } },
  webServer: [
    { command: 'cargo run -q -p rendlargent-core --example serveur -- --date 2026-12-22', cwd: '..', port: 4178, timeout: 300_000 },
    { command: 'npx vite', port: 5178 },
  ],
})
