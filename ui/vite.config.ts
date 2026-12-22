import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

// En développement, /api va au vrai moteur : `cargo run -p rendlargent-core --example serveur`.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  build: { target: 'es2022', assetsInlineLimit: 0 },
  server: { port: 5178, strictPort: true, proxy: { '/api': 'http://127.0.0.1:4178' } },
})
