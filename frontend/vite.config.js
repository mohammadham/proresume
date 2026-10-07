import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// The build output keeps the placeholder base `/REACTBASE/`; at serve time
// Laravel's SpaController swaps it for `url('/') . '/react'`, so the same
// dist works at any install path (domain root or a subdirectory).
export default defineConfig({
  plugins: [react()],
  base: '/REACTBASE/',
  build: {
    outDir: 'dist',
    assetsDir: 'assets',
  },
});
