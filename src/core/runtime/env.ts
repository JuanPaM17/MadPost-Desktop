/**
 * Deteccion centralizada del entorno de ejecucion.
 *
 * Tauri v2 inyecta `window.__TAURI_INTERNALS__` en el webview antes de que
 * cargue cualquier script. Este objeto NO existe en un navegador convencional.
 *
 * Uso:
 *   import { isDesktop, isWeb } from "@/core/runtime/env";
 *
 *   if (isDesktop) { // usar invoke(), plugin-sql, etc. }
 *   if (isWeb)     { // usar fetch() al servidor HTTP }
 *
 * Restricciones:
 * - No usar como mecanismo de seguridad ni autorizacion.
 * - No distribuir esta comprobacion por componentes individuales;
 *   centralizar la diferenciacion en servicios o en puntos de entrada.
 */

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

/** true cuando se ejecuta dentro del webview de Tauri (Desktop). */
export const isDesktop: boolean =
  typeof window !== "undefined" && window.__TAURI_INTERNALS__ !== undefined;

/** true cuando se ejecuta en un navegador web convencional. */
export const isWeb: boolean = !isDesktop;
