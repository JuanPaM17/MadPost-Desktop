/**
 * Contexto de sesion web.
 *
 * Almacena el usuario autenticado, el nombre del servidor y las helpers
 * de permisos del Lote 3.3. Es independiente de SessionContext de Desktop.
 *
 * Uso:
 *   const { user, serverName, permissions } = useWebSession();
 *   const { user, serverName, logout } = useWebSession();
 */

import { createContext, useContext, type ReactNode } from "react";
import type { WebLoginResult } from "../webAuth";
import { canAccessModule, type WebModule } from "../webAuth";

export type WebSessionData = {
  user: WebLoginResult;
  serverName: string;
  /** Verifica si el usuario puede acceder a un modulo web segun sus permisos. */
  canAccess: (module: WebModule) => boolean;
  /** Inicia el flujo de cierre de sesion. */
  logout: () => void;
  /** Actualiza la informacion del usuario en el contexto (tras edicion de perfil). */
  updateUser: (patch: Partial<Pick<WebLoginResult, "username" | "displayName">>) => void;
};

const WebSessionCtx = createContext<WebSessionData | null>(null);

export function WebSessionProvider({
  user,
  serverName,
  onLogout,
  onUpdateUser,
  children,
}: {
  user: WebLoginResult;
  serverName: string;
  onLogout: () => void;
  onUpdateUser: (patch: Partial<Pick<WebLoginResult, "username" | "displayName">>) => void;
  children: ReactNode;
}) {
  const value: WebSessionData = {
    user,
    serverName,
    canAccess: (module) => canAccessModule(user.permissions, module),
    logout: onLogout,
    updateUser: onUpdateUser,
  };
  return <WebSessionCtx value={value}>{children}</WebSessionCtx>;
}

export function useWebSession(): WebSessionData {
  const ctx = useContext(WebSessionCtx);
  if (!ctx) throw new Error("useWebSession must be used inside WebSessionProvider");
  return ctx;
}
