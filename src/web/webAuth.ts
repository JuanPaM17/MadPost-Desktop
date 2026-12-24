/**
 * Cliente de autenticacion web.
 *
 * Llama a los endpoints /api/v1/auth/web-* del servidor Axum.
 * Las sesiones se mantienen via cookie HttpOnly; este modulo no toca
 * localStorage ni almacena credenciales en ninguna forma.
 *
 * Independiente del SessionContext de Desktop.
 *
 * # Tipos de error diferenciados
 *
 * - "auth"       : credenciales incorrectas, sesion invalida/expirada/revocada (401/403)
 * - "too_many"   : rate limiting activo (429)
 * - "network"    : servidor no disponible o error de red (connection/timeout)
 * - "server"     : error interno del servidor (5xx)
 *
 * Los errores de tipo "network" NO deben interpretarse como sesion expirada.
 * El caller decide si mostrar "sesion expirada" o "sin conexion".
 */

import { apiFetch } from "../infrastructure/http/httpClient";
import { isApiError } from "../core/contracts/ServerContract";

export type WebUser = {
  userId: string;
  username: string;
  displayName: string;
  role: string;
  permissions: string[];
  tenantId: string;
};

export type WebLoginResult = {
  userId: string;
  username: string;
  displayName: string;
  role: string;
  permissions: string[];
};

// ---------------------------------------------------------------------------
// Helpers de permisos (espejo de los codigos en permissions.ts)
// ---------------------------------------------------------------------------

/** Modulos disponibles en la interfaz web. */
export const WEB_ALLOWED_MODULES = ["home", "pos", "tables", "history", "profile"] as const;
export type WebModule = (typeof WEB_ALLOWED_MODULES)[number];

/** Verifica si el usuario tiene un permiso especifico. */
export function hasPermission(permissions: string[], code: string): boolean {
  return permissions.includes(code);
}

/** Verifica si el usuario tiene al menos uno de los permisos indicados. */
export function hasAnyPermission(permissions: string[], codes: string[]): boolean {
  return codes.some((c) => permissions.includes(c));
}

/**
 * Verifica si el usuario puede acceder a un modulo web.
 * Combina el filtro de modulos disponibles en web + el permiso requerido.
 *
 * Modulo -> permiso de acceso:
 * - home    -> siempre (no requiere permiso especifico)
 * - pos     -> pos.use
 * - tables  -> tables.use
 * - history -> history.view
 * - profile -> profile.view
 */
export function canAccessModule(permissions: string[], module: WebModule): boolean {
  switch (module) {
    case "home":    return true;
    case "pos":     return hasPermission(permissions, "pos.use");
    case "tables":  return hasPermission(permissions, "tables.use");
    case "history": return hasPermission(permissions, "history.view");
    case "profile": return hasPermission(permissions, "profile.view");
    default:        return false;
  }
}

export type WebAuthErrorKind = "auth" | "too_many" | "network" | "server";

export class WebAuthError extends Error {
  constructor(
    message: string,
    public readonly kind: WebAuthErrorKind,
  ) {
    super(message);
    this.name = "WebAuthError";
  }
}

/**
 * Autentica al usuario via POST /api/v1/auth/web-login.
 * El servidor establece la cookie de sesion; el cliente no recibe ni almacena token.
 */
export async function webLogin(username: string, password: string): Promise<WebLoginResult> {
  try {
    return await apiFetch<WebLoginResult>("/api/v1/auth/web-login", {
      method: "POST",
      body: { username, password },
    });
  } catch (err) {
    throw normalizeAuthError(err);
  }
}

/**
 * Obtiene la identidad del usuario autenticado en la sesion actual.
 *
 * Retorna:
 * - WebUser si la sesion es valida
 * - null si no hay sesion (401) - mostrar login
 * - Lanza WebAuthError con kind="network" si el servidor no esta disponible
 *
 * No lanza en caso de sesion inexistente/expirada (retorna null).
 * Solo lanza si hay un problema de red o error del servidor.
 */
export async function webGetMe(): Promise<WebUser | null> {
  try {
    return await apiFetch<WebUser>("/api/v1/auth/web-me");
  } catch (err) {
    if (isApiError(err)) {
      if (err.code === "unauthorized" || err.code === "forbidden") {
        return null; // sin sesion -> ir a login, no es un error
      }
      if (err.code === "connection" || err.code === "timeout") {
        throw new WebAuthError(err.message, "network");
      }
    }
    return null;
  }
}

/**
 * Cierra la sesion actual.
 * Solo invalida la sesion del solicitante; no afecta otras sesiones ni Desktop.
 *
 * Si la conexion esta interrumpida, se limpia el contexto frontend de todas formas
 * pero se notifica que la revocacion en el servidor puede no haberse completado.
 * Retorna true si la revocacion fue confirmada por el servidor.
 */
export async function webLogout(): Promise<boolean> {
  try {
    await apiFetch<void>("/api/v1/auth/web-logout", { method: "POST" });
    return true;
  } catch {
    // Error de red durante logout: el frontend igual limpia el estado.
    // La sesion puede quedar activa en el servidor hasta su expiracion natural.
    return false;
  }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

function normalizeAuthError(err: unknown): WebAuthError {
  if (isApiError(err)) {
    if (err.code === "unauthorized" || err.code === "forbidden") {
      return new WebAuthError(err.message, "auth");
    }
    if (err.code === "too_many_requests") {
      return new WebAuthError(err.message, "too_many");
    }
    if (err.code === "connection" || err.code === "timeout") {
      return new WebAuthError("No fue posible conectar con el servidor.", "network");
    }
  }
  const msg = err instanceof Error ? err.message : "Error inesperado.";
  return new WebAuthError(msg, "server");
}
