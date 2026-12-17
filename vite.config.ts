import path from "node:path";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [react()],

  // Bundle these up front: found mid-session they make Vite re-bundle, and an open
  // window then mixes old and new bundles ("Outdated Optimize Dep") until reloaded.
  optimizeDeps: {
    include: ["@tauri-apps/plugin-dialog", "@tauri-apps/plugin-opener", "@tauri-apps/api/core", "@tauri-apps/api/event"],
  },

  resolve: {
    alias: {
      "@": path.resolve(__dirname, "src"),
    },
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    // WebView2 on Windows often connects via 127.0.0.1; host:false can bind IPv6-only ([::1]).
    host: host || "127.0.0.1",
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
