import { isDesktop } from "../../core/runtime/env";

/**
 * Notifica a los clientes Web conectados via WS que el catálogo cambió.
 * kind: "products" | "categories" | "additions" | "combos" | "sauces"
 * Solo se ejecuta en Desktop; en Web no existe el invoke de Tauri.
 */
export function broadcastCatalogChanged(kind: string) {
  if (!isDesktop()) return;
  import("@tauri-apps/api/core").then(({ invoke }) => {
    void invoke("broadcast_catalog_changed", { kind }).catch(() => {});
  });
}
