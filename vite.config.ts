import { defineConfig } from "vite";

export default defineConfig({
  clearScreen: false,
  envPrefix: ["VITE_", "TAURI_"],
  server: {
    port: 5173,
    strictPort: true,
    watch: {
      // Rust build output is full of short-lived, locked binaries. Watching it
      // crashes the dev server on Windows and is never useful for the webview.
      ignored: ["**/target/**", "**/src-tauri/**", "**/dist/**"]
    }
  },
  build: { target: "es2021", outDir: "dist", emptyOutDir: true }
});
