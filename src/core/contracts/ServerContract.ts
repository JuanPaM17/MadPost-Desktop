/**
 * Contrato compartido: estado del servidor local.
 *
 * Abstracts la diferencia entre:
 * - Desktop: invoke("mobile_api_status") via Tauri IPC
 * - Web:     GET /madpost-discovery (endpoint publico de Axum)
 *
 * Este es el unico contrato implementado en el Lote 2.2.
 * Los contratos comerciales (catalog, sales, tables, cash) se documentan
 * en la matriz de operaciones como pendientes para lotes posteriores.
 */

/** Resultado normalizado devuelto por ambos adaptadores. */
export interface ServerStatus {
  active: boolean;
  version: string;
  port: number;
  /** IP principal de la maquina en la LAN (disponible en Desktop, null en Web). */
  primaryIp: string | null;
  /** Todas las IPs LAN disponibles (disponible en Desktop, puede incluir la actual en Web). */
  localIps: string[];
}

/** Contrato de comunicacion con el servidor local. */
export interface ServerContract {
  /** Consulta el estado actual del servidor. Nunca lanza: devuelve active:false en caso de error. */
  status(): Promise<ServerStatus>;
}

// ---------------------------------------------------------------------------
// Estructura de error normalizada compartida entre adaptadores
// ---------------------------------------------------------------------------

export type ApiErrorCode =
  | "connection"        // Sin conexion al servidor / red caida
  | "timeout"           // La solicitud supero el tiempo maximo de espera
  | "unauthorized"      // 401: sesion invalida o token expirado
  | "forbidden"         // 403: permisos insuficientes
  | "not_found"         // 404: recurso no encontrado
  | "conflict"          // 409: conflicto de concurrencia
  | "too_many_requests" // 429: rate limiting activo
  | "not_implemented"   // 501: operacion aun no disponible en este entorno
  | "server_error"      // 5xx: error interno del servidor
  | "invalid_response"; // La respuesta no es JSON valido o tiene formato inesperado

export interface ApiError extends Error {
  code: ApiErrorCode;
  /** Codigo HTTP original si aplica. */
  httpStatus?: number;
}

export function isApiError(err: unknown): err is ApiError {
  return err instanceof Error && "code" in err;
}
