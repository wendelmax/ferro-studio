import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

const repositoryRoot = fileURLToPath(new URL("../..", import.meta.url));

// Configuração recomendada pelo Tauri: porta fixa, sem limpar a tela do
// terminal (para ver os erros do Rust) e alvo compatível com as WebViews.
export default defineConfig({
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    fs: { allow: [repositoryRoot] },
    watch: { ignored: ["**/src-tauri/**"] },
  },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: {
    rolldownOptions: {
      input: {
        ide: fileURLToPath(new URL("./index.html", import.meta.url)),
      },
      output: {
        codeSplitting: {
          groups: [
            {
              name: "codemirror-view",
              test: /node_modules[\\/]@codemirror[\\/]view/,
              priority: 30,
            },
            {
              name: "codemirror",
              test: /node_modules[\\/](@codemirror|@lezer)[\\/]/,
              priority: 20,
            },
            {
              name: "tauri",
              test: /node_modules[\\/]@tauri-apps[\\/]/,
              priority: 10,
            },
            {
              name: "designer",
              test: /src[\\/]designer[\\/]/,
              priority: 5,
            },
            {
              name: "learning",
              test: /src[\\/]learning[\\/]/,
              priority: 5,
            },
            {
              name: "workspace",
              test: /src[\\/]workspace[\\/]/,
              priority: 5,
            },
          ],
        },
      },
    },
    target: "es2021",
    minify: !process.env.TAURI_ENV_DEBUG,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
});
