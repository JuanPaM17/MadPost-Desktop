/**
 * Cliente HTTP reutilizable para el adaptador web.
 *
 * - Usa URLs relativas: el origen siempre es el servidor Axum que sirvio el frontend.
 *   En desarrollo: Vite proxy reenvia /api/* al puerto 8765.
 *   En produccion: Axum sirve el frontend y las peticiones van al mismo origen.
 * - No hardcodea localhost ni ningun puerto.
 * - Gestiona cabeceras, timeout, cancelacion y errores de forma centralizada.
 * - Preparado para incluir Authorization en la Fase 3; por ahora no lo hace.
 */

import type { ApiError } from "../../core/contracts/ServerContract";

export const HTTP_TIMEOUT_MS = 8000;

/** Realiza un fetch con timeout, cabeceras JSON y manejo centralizado de errores. */
export async function apiFetch<T>(
  path: string,
  options: {
    method?: "GET" | "POST" | "PATCH" | "PUT" | "DELETE";
    body?: unknown;
    signal?: AbortSignal;
    token?: string;
  } = {},
): Promise<T> {
  const { method = "GET", body, signal, token } = options;

  // Timeout propio si no viene signal externo
  const timeoutController = new AbortController();
  const timeoutId = setTimeout(() => timeoutController.abort(), HTTP_TIMEOUT_MS);

  // Combinar signal externo con timeout
  const combinedSignal = signal
    ? anySignal([signal, timeoutController.signal])
    : timeoutController.signal;

  const headers: Record<string, string> = {
    "Content-Type": "application/json",
    "Accept": "application/json",
  };
  if (token) {
    headers["Authorization"] = `Bearer ${token}`;
  }

  let response: Response;
  try {
    response = await fetch(path, {
      method,
      headers,
      body: body !== undefined ? JSON.stringify(body) : undefined,
      signal: combinedSignal,
    });
  } catch (err) {
    clearTimeout(timeoutId);
    if (err instanceof DOMException && err.name === "AbortError") {
      throw toApiError("timeout", "La solicitud excedio el tiempo de espera.");
    }
    throw toApiError("connection", "No fue posible conectar con el servidor.");
  }

  clearTimeout(timeoutId);

  if (response.status === 204) {
    return undefined as unknown as T;
  }

  let json: unknown;
  try {
    json = await response.json();
  } catch {
    throw toApiError("invalid_response", `Respuesta no valida del servidor (HTTP ${response.status}).`);
  }

  if (!response.ok) {
    const message = (json as { error?: string })?.error ?? `Error HTTP ${response.status}.`;
    const code = httpStatusToCode(response.status);
    throw toApiError(code, message, response.status);
  }

  return json as T;
}

function toApiError(
  code: ApiError["code"],
  message: string,
  httpStatus?: number,
): ApiError {
  const err = new Error(message) as Error & ApiError;
  err.code = code;
  err.message = message;
  if (httpStatus !== undefined) err.httpStatus = httpStatus;
  return err;
}

function httpStatusToCode(status: number): ApiError["code"] {
  if (status === 401) return "unauthorized";
  if (status === 403) return "forbidden";
  if (status === 404) return "not_found";
  if (status === 409) return "conflict";
  if (status === 429) return "too_many_requests";
  if (status === 501) return "not_implemented";
  if (status >= 500) return "server_error";
  return "server_error";
}

/** Combina multiples AbortSignal: aborta si cualquiera aborta. */
function anySignal(signals: AbortSignal[]): AbortSignal {
  const controller = new AbortController();
  for (const signal of signals) {
    if (signal.aborted) {
      controller.abort();
      break;
    }
    signal.addEventListener("abort", () => controller.abort(), { once: true });
  }
  return controller.signal;
}
