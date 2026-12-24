/**
 * Hook de datos para la pantalla Inicio en modo Web.
 *
 * Llama a GET /api/v1/dashboard/summary (cookie de sesion via same-origin).
 * Refresca al montar y cuando se llama refresh() manualmente.
 *
 * Estados:
 *   loading  - primera carga o recarga en curso
 *   data     - informacion disponible del servidor
 *   error    - error de red o del servidor (data puede ser el ultimo valor conocido)
 */

import { useCallback, useEffect, useState } from "react";
import { apiFetch } from "../../infrastructure/http/httpClient";
import { isApiError } from "../../core/contracts/ServerContract";

export type DashboardCash = {
  open: false;
} | {
  open: true;
  id: string;
  sessionNumber: number;
  openedBy: string;
};

export type DashboardSummary = {
  cash: DashboardCash;
  activeProducts: number;
  totalTables: number;
  tablesWithOpenOrders: number;
  lowStockCount: number;
  /** Solo presente si el usuario tiene history.view */
  todaySales?: number;
  /** Solo presente si el usuario tiene history.view */
  todayTotal?: number;
};

export type DashboardState =
  | { status: "loading"; data: DashboardSummary | null }
  | { status: "ok"; data: DashboardSummary }
  | { status: "error"; data: DashboardSummary | null; kind: "network" | "server" | "auth" };

export function useDashboard() {
  const [state, setState] = useState<DashboardState>({ status: "loading", data: null });

  const refresh = useCallback(async () => {
    setState((prev) => ({ status: "loading", data: prev.data }));
    try {
      const data = await apiFetch<DashboardSummary>("/api/v1/dashboard/summary");
      setState({ status: "ok", data });
    } catch (err) {
      const kind = isApiError(err)
        ? err.code === "unauthorized" || err.code === "forbidden"
          ? "auth"
          : err.code === "connection" || err.code === "timeout"
          ? "network"
          : "server"
        : "server";
      setState((prev) => ({ status: "error", data: prev.data, kind }));
    }
  }, []);

  useEffect(() => { void refresh(); }, [refresh]);

  return { state, refresh };
}
