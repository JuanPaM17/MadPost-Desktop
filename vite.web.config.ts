import react from "@vitejs/plugin-react";
import { defineConfig, loadEnv } from "vite";
import packageJson from "./package.json";

// Compilacion separada para el frontend web servido por Axum en puerto 8765.
// - Punto de entrada: src/web-main.tsx
// - Salida: dist-web/   (nunca sobrescribe dist/ que es Desktop)
// - No contiene credenciales de Supabase, GitHub ni R2.
// - Importaciones de @tauri-apps/* son reemplazadas con stubs que lanzan un
//   error explicativo si alguna dependencia transitiva las invoca en el navegador.
//   El web entry no debe importarlas directamente; esto es una red de seguridad.

// Stubs para modulos exclusivos de Tauri.
// Cada modulo exporta solo las funciones que el codigo fuente usa,
// con una implementacion que falla claramente en el navegador.
const TAURI_STUB_CODE = `
export function invoke() { throw new Error("[web] invoke() no disponible fuera de Tauri Desktop."); }
export function listen() { throw new Error("[web] listen() no disponible fuera de Tauri Desktop."); }
export function emit() { throw new Error("[web] emit() no disponible fuera de Tauri Desktop."); }
export const appDataDir = () => { throw new Error("[web] appDataDir() no disponible fuera de Tauri Desktop."); };
export const join = () => { throw new Error("[web] join() no disponible fuera de Tauri Desktop."); };
export function open() { throw new Error("[web] open() no disponible fuera de Tauri Desktop."); }
export function save() { throw new Error("[web] save() no disponible fuera de Tauri Desktop."); }
export function copyFile() { throw new Error("[web] copyFile() no disponible fuera de Tauri Desktop."); }
export function exists() { throw new Error("[web] exists() no disponible fuera de Tauri Desktop."); }
export function remove() { throw new Error("[web] remove() no disponible fuera de Tauri Desktop."); }
export function relaunch() { throw new Error("[web] relaunch() no disponible fuera de Tauri Desktop."); }
export function exit() { throw new Error("[web] exit() no disponible fuera de Tauri Desktop."); }
export const check = () => { throw new Error("[web] updater.check() no disponible fuera de Tauri Desktop."); };
export default { load() { throw new Error("[web] plugin-sql no disponible fuera de Tauri Desktop."); } };
`;

function tauriStubPlugin() {
  const stubModules = new Set([
    "@tauri-apps/api/core",
    "@tauri-apps/api/event",
    "@tauri-apps/api/path",
    "@tauri-apps/plugin-dialog",
    "@tauri-apps/plugin-fs",
    "@tauri-apps/plugin-process",
    "@tauri-apps/plugin-sql",
    "@tauri-apps/plugin-updater",
  ]);
  return {
    name: "tauri-stubs",
    resolveId(id: string) {
      if (stubModules.has(id)) return `\0tauri-stub:${id}`;
      return null;
    },
    load(id: string) {
      if (id.startsWith("\0tauri-stub:")) return TAURI_STUB_CODE;
      return null;
    },
  };
}

export default defineConfig(({ mode }) => {
  const environment = loadEnv(mode, process.cwd(), "");

  return {
    define: {
      __MADPOST_ENV__: JSON.stringify({
        // Solo el campo publico necesario para construir la URL del servidor
        supabaseUrl: "",
        supabaseAnonKey: "",
        supabaseServiceRoleKey: "",
        r2Endpoint: "",
        r2AccessKeyId: "",
        r2SecretAccessKey: "",
        r2Bucket: "",
        r2Region: "auto",
        githubRepo: "",
        githubToken: "",
        madpostBaseUrl: environment["madpost.base_url"] ?? environment.VITE_MADPOST_BASE_URL ?? "https://madpost.bizzify.lat",
      }),
      __MADPOST_VERSION__: JSON.stringify(packageJson.version),
    },
    plugins: [react(), tauriStubPlugin()],
    clearScreen: false,
    // Punto de entrada dedicado para el bundle web
    root: ".",
    build: {
      outDir: "dist-web",
      emptyOutDir: true,
      rollupOptions: {
        input: { index: "index.web.html" },
        output: {
          // Renombrar index.web.html -> index.html en la salida
          entryFileNames: "assets/[name]-[hash].js",
          chunkFileNames: "assets/[name]-[hash].js",
          assetFileNames: "assets/[name]-[hash].[ext]",
        },
      },
    },
    server: {
      host: "127.0.0.1",
      port: 1421,
      strictPort: true,
      proxy: {
        // Redirige peticiones /api/v1 y /madpost-discovery al servidor Axum local
        "/api": {
          target: "http://127.0.0.1:8765",
          changeOrigin: false,
        },
        "/madpost-discovery": {
          target: "http://127.0.0.1:8765",
          changeOrigin: false,
        },
        "/ws": {
          target: "ws://127.0.0.1:8765",
          ws: true,
          changeOrigin: false,
        },
      },
      watch: {
        ignored: ["**/src-tauri/**", "**/dist/**", "**/dist-web/**"],
      },
    },
  };
});
