import { defineConfig } from "vite";

// Tauri expects a fixed port and fails if it is taken.
export default defineConfig({
  clearScreen: false,
  // Fonts stay files: the app's security policy has no inline ones.
  build: { assetsInlineLimit: (file) => (file.endsWith(".woff2") ? false : undefined) },
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
});
