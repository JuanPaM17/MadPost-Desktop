/**
 * Router web minimalista basado en History API.
 *
 * No agrega dependencias externas. El fallback SPA de Axum (ServeDir +
 * ServeFile(index.html)) garantiza que las rutas directas y recargas
 * siempre devuelvan el index.html, permitiendo que este modulo resuelva
 * la ruta a partir de window.location.pathname.
 *
 * Rutas registradas:
 *   /          -> home
 *   /pos       -> pos
 *   /mesas     -> tables
 *   /historial -> history
 *   /perfil    -> profile
 *   /login     -> (manejado por WebApp, no por este router)
 *
 * Las rutas desconocidas se redirigen a home o login segun el estado
 * de sesion del caller.
 */

export type WebRoute = "home" | "pos" | "tables" | "history" | "profile";

export const ROUTE_PATHS: Record<WebRoute, string> = {
  home:    "/",
  pos:     "/pos",
  tables:  "/mesas",
  history: "/historial",
  profile: "/perfil",
};

const PATH_TO_ROUTE: Record<string, WebRoute> = {
  "/":          "home",
  "/pos":       "pos",
  "/mesas":     "tables",
  "/historial": "history",
  "/perfil":    "profile",
};

/** Resuelve la ruta actual del navegador a un WebRoute. */
export function resolveCurrentRoute(): WebRoute | null {
  const path = window.location.pathname;
  return PATH_TO_ROUTE[path] ?? null;
}

/** Navega a una ruta sin recargar la pagina. */
export function navigateTo(route: WebRoute): void {
  const path = ROUTE_PATHS[route];
  if (window.location.pathname !== path) {
    window.history.pushState(null, "", path);
  }
  // Disparar evento para que los listeners de popstate/custom actualicen la UI.
  window.dispatchEvent(new PopStateEvent("popstate"));
}

/** Remplaza la ruta actual sin agregar al historial. */
export function replaceTo(route: WebRoute): void {
  const path = ROUTE_PATHS[route];
  window.history.replaceState(null, "", path);
  window.dispatchEvent(new PopStateEvent("popstate"));
}

/** Hook-like: suscribe a cambios de ruta (popstate). Retorna cleanup. */
export function onRouteChange(callback: () => void): () => void {
  window.addEventListener("popstate", callback);
  return () => window.removeEventListener("popstate", callback);
}
