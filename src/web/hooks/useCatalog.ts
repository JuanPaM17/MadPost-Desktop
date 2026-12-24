/**
 * Hook de datos para el catálogo de productos en modo Web.
 *
 * Carga en paralelo: categorias, productos, adiciones, combos, salsas.
 * Mismo modelo de datos que PosService para reutilizar los componentes
 * visuales de ProductCatalog.tsx sin modificarlos.
 */

import { useCallback, useEffect, useRef, useState } from "react";
import { apiFetch } from "../../infrastructure/http/httpClient";
import type { PosAddition, PosCategory, PosCombo, PosProduct, PosSauce } from "../../features/pos/PosService";

export type CatalogState =
  | { status: "loading" }
  | { status: "ok"; categories: PosCategory[]; products: PosProduct[]; combos: PosCombo[]; additions: PosAddition[]; sauces: PosSauce[]; maxSauces: number }
  | { status: "error"; message: string };

// Shapes que devuelve la API (camelCase desde Rust)
type ApiCategory = { id: string; name: string; showAdditions: boolean; showSauces: boolean; sortOrder: number };
type ApiProduct = { id: string; name: string; categoryId: string; categoryName: string; price: number; originalPrice: number; description: string | null; stock: number | null; showAdditions: boolean; showSauces: boolean; options: string[] };
type ApiAddition = { id: string; name: string; price: number; stock: number | null };
type ApiSauce = { id: string; name: string };
type ApiComboItem = { productId: string; name: string; quantity: number; showAdditions: boolean; showSauces: boolean; options: string[] };
type ApiCombo = { id: string; name: string; price: number; active: boolean; items: ApiComboItem[] };

export function useCatalog() {
  const [state, setState] = useState<CatalogState>({ status: "loading" });

  const load = useCallback(async () => {
    setState({ status: "loading" });
    try {
      const [rawCategories, rawProducts, rawAdditions, rawCombos, rawSauces, saucesConfig] = await Promise.all([
        apiFetch<ApiCategory[]>("/api/v1/catalog/categories"),
        apiFetch<ApiProduct[]>("/api/v1/catalog/products"),
        apiFetch<ApiAddition[]>("/api/v1/catalog/additions"),
        apiFetch<ApiCombo[]>("/api/v1/catalog/combos"),
        apiFetch<ApiSauce[]>("/api/v1/catalog/sauces"),
        apiFetch<{ maxSauces: number }>("/api/v1/config/max-sauces").catch(() => ({ maxSauces: 3 })),
      ]);

      // Adaptar al formato que espera PosService / ProductCatalog
      const categories: PosCategory[] = rawCategories.map((c) => ({ id: c.id, name: c.name }));

      const products: PosProduct[] = rawProducts.map((p) => ({
        id: p.id,
        name: p.name,
        description: p.description,
        price: p.price,
        originalPrice: p.originalPrice ?? p.price,
        categoryId: p.categoryId || null,
        categoryName: p.categoryName || null,
        showAdditions: p.showAdditions,
        showSauces: p.showSauces,
        stock: p.stock ?? null,
        options: p.options ?? [],
      }));

      const additions: PosAddition[] = rawAdditions.map((a) => ({
        id: a.id,
        name: a.name,
        price: a.price,
        stock: a.stock ?? null,
      }));

      const sauces: PosSauce[] = rawSauces.map((s) => ({ id: s.id, name: s.name }));

      const combos: PosCombo[] = rawCombos
        .filter((c) => c.active)
        .map((c) => ({
          id: c.id,
          name: c.name,
          price: c.price,
          items: c.items.map((item) => ({
            productId: item.productId,
            name: item.name,
            quantity: item.quantity,
            showAdditions: item.showAdditions,
            showSauces: item.showSauces,
            options: item.options ?? [],
          })),
        }));

      const maxSauces = Math.max(1, saucesConfig.maxSauces ?? 3);

      setState({ status: "ok", categories, products, combos, additions, sauces, maxSauces });
    } catch (err) {
      const message = err instanceof Error ? err.message : "Error al cargar el catalogo.";
      setState({ status: "error", message });
    }
  }, []);

  useEffect(() => { void load(); }, [load]);

  // WS: recarga el catalogo cuando Desktop cambia algo relevante
  const wsRef = useRef<WebSocket | null>(null);
  useEffect(() => {
    const proto = window.location.protocol === "https:" ? "wss" : "ws";
    const url = `${proto}://${window.location.host}/api/v1/ws`;
    let ws: WebSocket;
    let reconnectTimer: ReturnType<typeof setTimeout>;

    function connect() {
      ws = new WebSocket(url);
      wsRef.current = ws;
      ws.onmessage = (ev) => {
        try {
          const msg = JSON.parse(ev.data as string) as { type?: string };
          if (msg.type === "CATALOG_CHANGED") void load();
        } catch { /* ignorar mensajes malformados */ }
      };
      ws.onclose = () => {
        reconnectTimer = setTimeout(connect, 5000);
      };
    }

    connect();
    return () => {
      clearTimeout(reconnectTimer);
      ws?.close();
      wsRef.current = null;
    };
  }, [load]);

  return { state, reload: load };
}
