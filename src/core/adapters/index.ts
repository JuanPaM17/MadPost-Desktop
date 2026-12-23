/**
 * Punto central de seleccion de adaptadores.
 *
 * Los componentes y hooks importan desde aqui, nunca directamente
 * desde DesktopServerAdapter o WebServerAdapter.
 *
 * La seleccion se hace una sola vez al cargar el modulo, basada en
 * isDesktop de src/core/runtime/env.ts.
 *
 * Patron: simple module-level singleton (no framework de DI necesario).
 * Si el proyecto escala a pruebas unitarias que necesiten mock,
 * exponer un setter es suficiente sin introducir un contenedor de DI.
 */

import { isDesktop } from "../runtime/env";
import type { ServerContract } from "../contracts/ServerContract";

// Importaciones dinamicas para mantener el bundle web libre del adaptador Desktop.
// En tiempo de build, Vite/Rollup puede eliminar el codigo no alcanzable
// gracias a que isDesktop se evalua en runtime, pero los stubs de Tauri en
// vite.web.config.ts garantizan que aunque el import se incluya en el bundle,
// no lanzara errores hasta que se llame.
//
// Si la separacion en bundle size fuera critica, usar dynamic import().
// Por ahora el adaptador Desktop tiene dependencias de @tauri-apps que ya estan
// correctamente stubbeadas en el bundle web.

import { desktopServerAdapter } from "./DesktopServerAdapter";
import { webServerAdapter } from "./WebServerAdapter";

/** Implementacion activa del contrato de servidor segun el entorno. */
export const serverAdapter: ServerContract = isDesktop
  ? desktopServerAdapter
  : webServerAdapter;

// Exportar contratos y tipos compartidos para que los componentes
// no necesiten conocer la ruta interna de contracts/.
export type { ServerStatus, ServerContract, ApiError, ApiErrorCode } from "../contracts/ServerContract";
export { isApiError } from "../contracts/ServerContract";
