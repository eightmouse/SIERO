import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const host = process.env.TAURI_DEV_HOST;
// Nested worktrees and build output of this checkout. Anchored here, so a server started inside a worktree still watches it.
const here = fileURLToPath(new URL(".", import.meta.url)).replaceAll("\\", "/");
const outside = [".worktrees", "standalone"].map((dir) => `${here}${dir}/**`);

// Tauri expects a fixed port and must not have the terminal cleared under it.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**", "**/crates/**", "**/pipeline/**", "**/target/**", "**/design/**", ...outside] },
  },
  build: {
    target: "es2022",
    sourcemap: false,
  },
});
