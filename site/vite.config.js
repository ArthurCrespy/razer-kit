import { defineConfig } from "vite";

export default defineConfig({
  // Relative URLs, because GitHub Pages serves the site under /razer-kit/
  base: "./",
  build: { emptyOutDir: true },
});
