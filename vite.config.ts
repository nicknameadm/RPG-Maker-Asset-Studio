import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { defineConfig, transformWithOxc, type Plugin } from 'vite';
import solid from '@solidjs/vite-plugin';
import process from 'node:process';

const host = process.env.TAURI_DEV_HOST;
const themeInitSource = path.resolve(process.cwd(), 'src', 'theme-init.ts');

// The theme must be applied synchronously in <head> before first paint, so compile
// the TypeScript source and inline it as a classic script instead of bundling a module.
function inlineThemeInit(): Plugin {
  return {
    name: 'inline-theme-init',
    async transformIndexHtml() {
      const source = await readFile(themeInitSource, 'utf8');
      const { code } = await transformWithOxc(source, themeInitSource, {
        lang: 'ts',
        target: 'es2026',
      });
      return [
        {
          tag: 'script',
          children: code,
          injectTo: 'head',
        },
      ];
    },
    handleHotUpdate({ file, server }) {
      if (file === themeInitSource) {
        server.ws.send({ type: 'full-reload' });
        return [];
      }
    },
  };
}

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [inlineThemeInit(), solid()],

  // Tauri expects a fixed port and must not have its Rust errors hidden by Vite.
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: 'ws',
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
}));
