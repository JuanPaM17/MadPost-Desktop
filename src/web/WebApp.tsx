/**
 * Punto de entrada de la aplicacion web de MadPost.
 *
 * Flujo al cargar:
 *   1. GET /madpost-discovery -> verifica servidor y obtiene nombre del negocio.
 *      Si falla: pantalla "servidor no disponible".
 *   2. GET /api/v1/auth/web-me -> intenta restaurar sesion existente (cookie).
 *      Si hay sesion: ir a la interfaz principal (WebLayout).
 *      Si no hay sesion (401): ir a WebLoginView.
 *      Si falla por red: pantalla "sin conexion" (NO se interpreta como sesion expirada).
 *
 * # Comportamiento de errores diferenciado
 *
 * - Desconexion temporal: no cierra sesion, muestra aviso y boton de reintentar.
 * - Sesion expirada/revocada (401 en web-me): va al login con mensaje neutral.
 * - Servidor detenido: pantalla de error con boton de reintentar.
 *
 * # Independencia de sesiones
 *
 * Este componente no toca SessionContext de Desktop en ningun momento.
 */

import { useCallback, useEffect, useState } from "react";
import { Box, Button, Flex, Spinner, Text } from "@chakra-ui/react";
import { WifiOff } from "lucide-react";
import { WebLoginView } from "./WebLoginView";
import { webGetMe, WebAuthError } from "./webAuth";
import type { WebLoginResult } from "./webAuth";
import { apiFetch } from "../infrastructure/http/httpClient";
import { isApiError } from "../core/contracts/ServerContract";
import { WebSessionProvider } from "./context/WebSessionContext";
import { WebLayout } from "./layout/WebLayout";
import { WebHomeScreen } from "./screens/WebHomeScreen";
import { WebPosScreen } from "./screens/WebPosScreen";
import { WebTablesScreen } from "./screens/WebTablesScreen";
import { WebHistoryScreen } from "./screens/WebHistoryScreen";
import { WebProfileScreen } from "./screens/WebProfileScreen";
import { WebNotFound } from "./screens/WebNotFound";
import {
  resolveCurrentRoute,
  navigateTo,
  onRouteChange,
  replaceTo,
} from "./router/webRouter";
import type { WebRoute } from "./router/webRouter";
import { canAccessModule } from "./webAuth";
import { AppToaster } from "../components/ui/AppToaster";

type AppState =
  | { kind: "loading" }
  | { kind: "no_server"; retryable: boolean }
  | { kind: "network_error" }         // servidor existia pero fallo la consulta de sesion
  | { kind: "login"; serverName: string }
  | { kind: "home"; user: WebLoginResult; serverName: string };

export function WebApp() {
  const [state, setState] = useState<AppState>({ kind: "loading" });
  const [serverName, setServerName] = useState("MadPost");

  const init = useCallback(async () => {
    setState({ kind: "loading" });

    // 1. Verificar servidor y obtener nombre del negocio
    let name = "MadPost";
    try {
      const discovery = await apiFetch<{ tenantName?: string }>("/madpost-discovery");
      name = discovery.tenantName ?? "MadPost";
      setServerName(name);
    } catch (err) {
      const retryable = isApiError(err) && (err.code === "connection" || err.code === "timeout");
      setState({ kind: "no_server", retryable });
      return;
    }

    // 2. Intentar restaurar sesion existente (cookie HttpOnly)
    try {
      const me = await webGetMe();
      if (me) {
        setState({ kind: "home", user: { ...me, permissions: me.permissions ?? [] }, serverName: name });
      } else {
        setState({ kind: "login", serverName: name });
      }
    } catch (err) {
      if (err instanceof WebAuthError && err.kind === "network") {
        // Error de red al verificar sesion: no interpretar como sesion invalida.
        // Mostrar error de conexion con opcion de reintentar.
        setState({ kind: "network_error" });
      } else {
        setState({ kind: "login", serverName: name });
      }
    }
  }, []);

  useEffect(() => { void init(); }, [init]);

  if (state.kind === "loading") {
    return (
      <Flex minH="100vh" align="center" justify="center" bg="gray.50" direction="column" gap="3">
        <Spinner color="#6366f1" borderWidth="2px" />
        <Text fontSize="sm" color="gray.500">Conectando...</Text>
      </Flex>
    );
  }

  if (state.kind === "no_server" || state.kind === "network_error") {
    const isNetworkError = state.kind === "network_error";
    return (
      <Flex minH="100vh" align="center" justify="center" bg="gray.50" p="6">
        <Box
          maxW="360px"
          w="full"
          bg="white"
          borderRadius="xl"
          boxShadow="md"
          p="8"
          textAlign="center"
        >
          <Flex justify="center" mb="4">
            <WifiOff size={40} color="#dc2626" />
          </Flex>
          <Text fontWeight="bold" fontSize="lg" color="gray.800" mb="2">
            {isNetworkError ? "Sin conexion" : "Servidor no disponible"}
          </Text>
          <Text fontSize="sm" color="gray.500" mb="5">
            {isNetworkError
              ? "Se perdio la conexion con el servidor. Tu sesion sigue activa; reintenta cuando recuperes la conexion."
              : "No fue posible conectar con MadPost. Verifica que la aplicacion de escritorio este abierta y el servidor local este habilitado."}
          </Text>
          <Button
            colorPalette="purple"
            variant="outline"
            size="sm"
            onClick={() => void init()}
          >
            Intentar de nuevo
          </Button>
        </Box>
      </Flex>
    );
  }

  if (state.kind === "login") {
    return (
      <WebLoginView
        serverName={state.serverName}
        onLogin={(result) => setState({ kind: "home", user: result, serverName: state.serverName })}
      />
    );
  }

  return (
    <WebSessionProvider
      user={state.user}
      serverName={state.serverName}
      onLogout={() => setState({ kind: "login", serverName })}
      onUpdateUser={(patch) =>
        setState((prev) =>
          prev.kind === "home"
            ? { ...prev, user: { ...prev.user, ...patch } }
            : prev
        )
      }
    >
      <WebMain user={state.user} />
      <AppToaster />
    </WebSessionProvider>
  );
}

/** Componente interno que maneja el router una vez autenticado. */
function WebMain({ user }: { user: WebLoginResult }) {
  const [route, setRoute] = useState<WebRoute | null>(() => resolveCurrentRoute());

  useEffect(() => {
    const cleanup = onRouteChange(() => setRoute(resolveCurrentRoute()));
    return cleanup;
  }, []);

  const handleNavigate = useCallback((r: WebRoute) => {
    navigateTo(r);
  }, []);

  // Ruta resuelta: si es null o sin acceso, redirigir a home
  const resolved: WebRoute = (() => {
    if (!route) return "home";
    if (route === "home") return "home";
    if (!canAccessModule(user.permissions, route)) return "home";
    return route;
  })();

  // Sincronizar URL si se redirigio silenciosamente
  useEffect(() => {
    if (route !== resolved) {
      replaceTo(resolved);
    }
  }, [route, resolved]);

  return (
    <WebLayout current={resolved} onNavigate={handleNavigate}>
      <RouteContent route={resolved} onNavigate={handleNavigate} onGoHome={() => handleNavigate("home")} />
    </WebLayout>
  );
}

function RouteContent({ route, onNavigate, onGoHome }: { route: WebRoute; onNavigate: (r: WebRoute) => void; onGoHome: () => void }) {
  switch (route) {
    case "home":    return <WebHomeScreen onNavigate={onNavigate} />;
    case "pos":     return <WebPosScreen />;
    case "tables":  return <WebTablesScreen />;
    case "history": return <WebHistoryScreen />;
    case "profile": return <WebProfileScreen />;
    default:        return <WebNotFound onGoHome={onGoHome} />;
  }
}
