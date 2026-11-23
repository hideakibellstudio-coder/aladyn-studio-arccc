import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import path from 'path';
import {defineConfig} from 'vite';

export default defineConfig(() => {
  return {
    plugins: [react(), tailwindcss()],
    resolve: {
      alias: {
        '@': path.resolve(import.meta.dirname, '.'),
      },
    },
    server: {
      // Vite serves the local Tauri WebView during desktop development.
      // HMR can be disabled for deterministic no-watch validation runs.
      hmr: process.env.DISABLE_HMR !== 'true',
      // Disable file watching when DISABLE_HMR is true to reduce background CPU.
      watch: process.env.DISABLE_HMR === 'true' ? null : {},
    },
  };
});
