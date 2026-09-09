import { defineConfig } from "vite";
import { resolve } from "path";

// Tauri expects a fixed, predictable port and no clearing of the terminal.
export default defineConfig({
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    target: "safari13",
    outDir: "dist",
    emptyOutDir: true,
    rollupOptions: {
      input: {
        pet: resolve(__dirname, "pet.html"),
        settings: resolve(__dirname, "settings.html"),
        region: resolve(__dirname, "region.html"),
      },
    },
  },
});
