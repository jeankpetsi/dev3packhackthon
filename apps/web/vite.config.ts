import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, loadEnv } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { VitePWA } from "vite-plugin-pwa";

const webDir = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(webDir, "../..");

export default defineConfig(({ mode }) => {
  const fromWeb = loadEnv(mode, webDir, "VITE_");
  const fromRoot = loadEnv(mode, repoRoot, "VITE_");
  process.env.VITE_API_URL ??= fromWeb.VITE_API_URL || fromRoot.VITE_API_URL || "";
  process.env.VITE_SUPABASE_URL ??= fromWeb.VITE_SUPABASE_URL || fromRoot.VITE_SUPABASE_URL || "";
  process.env.VITE_SUPABASE_ANON_KEY ??=
    fromWeb.VITE_SUPABASE_ANON_KEY || fromRoot.VITE_SUPABASE_ANON_KEY || "";

  let apiHost = "";
  try {
    apiHost = process.env.VITE_API_URL ? new URL(process.env.VITE_API_URL).host : "";
  } catch {
    apiHost = "";
  }

  return {
    envDir: webDir,
  plugins: [
    tailwindcss(),
    react(),
    VitePWA({
      registerType: "autoUpdate",
      manifest: {
        name: "ProofNews",
        short_name: "ProofNews",
        description: "Vérification assistée de contenus numériques",
        lang: "fr",
        start_url: "/",
        display: "standalone",
        background_color: "#F8FAFC",
        theme_color: "#101D35",
        icons: [
          {
            src: "/icon.svg",
            sizes: "any",
            type: "image/svg+xml",
            purpose: "any",
          },
        ],
      },
      workbox: {
        navigateFallback: "/index.html",
        runtimeCaching: [
          {
            urlPattern: ({ url }) =>
              url.pathname.startsWith("/api") || (Boolean(apiHost) && url.host === apiHost),
            handler: "NetworkOnly",
          },
        ],
      },
    }),
  ],
  server: {
    port: 5173,
    proxy: {
      "/api": "http://localhost:4000",
    },
  },
  preview: {
    port: 4173,
    proxy: {
      "/api": "http://localhost:4000",
    },
  },
};
});
