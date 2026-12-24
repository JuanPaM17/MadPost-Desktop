/**
 * Pantalla Punto de Venta - modo Web.
 *
 * Reutiliza los componentes visuales de ProductCatalog.tsx
 * (CategoryBar, ProductGrid, AdditionsModal, SaucesModal, OptionModal, MiniCart-equivalente).
 * Los datos vienen de useCatalog (5 endpoints en paralelo).
 *
 * No soporta: insumos ask (sin endpoint API), impresion, caja.
 * El flujo de agregar replica ProductCatalogPanel sin las llamadas a posService.
 */

import { Badge, Box, Button, Flex, Heading, Spinner, Text } from "@chakra-ui/react";
import { Minus, Pencil, Plus, ShoppingCart, Trash2, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  AdditionsModal,
  CategoryBar,
  filterItems,
  money,
  OptionModal,
  ProductGrid,
  SaucesModal,
  type CartChild,
  type CartItem,
  type PosGridItem,
  type SelectedCategory,
  itemExtras,
} from "../../features/pos/ProductCatalog";
import { CheckoutModal } from "../../features/pos/PosView";
import { SearchInput } from "../../components/ui/SearchInput";
import { useCatalog } from "../hooks/useCatalog";
import { apiFetch } from "../../infrastructure/http/httpClient";
import { notify } from "../../components/ui/AppToaster";
import type { PosAddition, PosCategory, PosCombo, PosProduct, PosSauce } from "../../features/pos/PosService";
import type { DeliveryType } from "../../features/config/BusinessConfigService";

// ---------------------------------------------------------------------------
// Tipos de pasos del flujo de agregar (sin supplyAsk)
// ---------------------------------------------------------------------------
type PendingStep =
  | { type: "stockConfirm"; item: PosGridItem }
  | { type: "option"; item: PosGridItem; childId: string; options: string[] }
  | { type: "additions"; item: PosGridItem & { kind: "product" } }
  | { type: "sauces"; item: PosGridItem & { kind: "product" } }
  | { type: "comboChildStep"; item: PosGridItem & { kind: "combo" }; childIdx: number; additionsByChild: Map<string, Record<string, number>> };

// ---------------------------------------------------------------------------
// StockConfirmDialog
// ---------------------------------------------------------------------------
function StockConfirmDialog({ name, onCancel, onConfirm }: { name: string; onCancel: () => void; onConfirm: () => void }) {
  return (
    <Flex position="fixed" inset="0" zIndex="modal" bg="blackAlpha.600" align="center" justify="center" p="4">
      <Box w="full" maxW="380px" bg="white" p="6" boxShadow="2xl" borderRadius="md">
        <Text fontWeight="bold" mb="3">Sin stock</Text>
        <Text color="gray.600" fontSize="sm" mb="6">{name} no tiene stock disponible. ¿Deseas agregarlo igualmente?</Text>
        <Flex justify="end" gap="3">
          <Button variant="outline" onClick={onCancel}>Cancelar</Button>
          <Button colorPalette="orange" onClick={onConfirm}>Agregar igual</Button>
        </Flex>
      </Box>
    </Flex>
  );
}

// ---------------------------------------------------------------------------
// WebCartPanel — carrito lateral (similar a MiniCart en ProductCatalog)
// ---------------------------------------------------------------------------
function WebCartPanel({ items, additions, sauces, onRemove, onClone, onEditAdditions, onEditSauces, onEditOption, total, onCheckout, fullHeight }: {
  items: CartItem[];
  additions: PosAddition[];
  sauces: PosSauce[];
  onRemove: (key: string) => void;
  onClone: (key: string) => void;
  onEditAdditions: (key: string, childId?: string) => void;
  onEditSauces: (key: string, childId?: string) => void;
  onEditOption: (key: string, childId?: string) => void;
  total: number;
  onCheckout: () => void;
  fullHeight?: boolean;
}) {
  return (
    <Flex direction="column" w={fullHeight ? "full" : "280px"} shrink="0" borderLeftWidth={fullHeight ? "0" : "1px"} borderColor="gray.200" bg="gray.50" h="full" minH="0">
      <Flex px="4" py="3" align="center" gap="2" borderBottomWidth="1px" borderColor="gray.200" bg="white">
        <ShoppingCart size={16} color="#4f46e5" />
        <Text fontWeight="semibold" fontSize="sm">Pedido actual</Text>
        {items.length > 0 ? <Badge colorPalette="purple" ml="auto">{items.length}</Badge> : null}
      </Flex>

      {items.length === 0
        ? <Flex flex="1" align="center" justify="center" p="4"><Text color="gray.400" fontSize="xs" textAlign="center">Agrega productos para verlos aqui.</Text></Flex>
        : (
          <Box flex="1" minH="0" overflowY="auto" p="3">
            {items.map((item) => (
              <Box key={item.key} mb="3" pb="3" borderBottomWidth="1px" borderColor="gray.200">
                <Flex justify="space-between" align="start" gap="1">
                  <Box minW="0">
                    <Text fontSize="sm" fontWeight="semibold" truncate>{item.quantity > 1 ? `${item.quantity}x ` : ""}{item.name}</Text>
                    {item.kind === "combo" ? <Badge size="xs" colorPalette="blue" variant="subtle" mt="0.5">Combo</Badge> : null}
                  </Box>
                  <Flex gap="1" flexShrink="0">
                    <Button size="xs" variant="ghost" colorPalette="purple" onClick={() => onClone(item.key)}><Plus size={13} /></Button>
                    <Button size="xs" variant="ghost" colorPalette="red" onClick={() => onRemove(item.key)}><Trash2 size={13} /></Button>
                  </Flex>
                </Flex>
                {item.options.length > 0
                  ? <Button size="xs" variant="ghost" colorPalette="orange" mt="0.5" onClick={() => onEditOption(item.key)}>
                      <Pencil size={11} /> Opcion: {item.selectedOption ?? "—"}
                    </Button>
                  : null}
                {item.showAdditions
                  ? <Button size="xs" variant="ghost" colorPalette="purple" onClick={() => onEditAdditions(item.key)}>
                      {Object.values(item.additions).some((q) => q > 0)
                        ? additions.filter((a) => (item.additions[a.id] ?? 0) > 0).map((a) => `${item.additions[a.id]}x ${a.name}`).join(", ")
                        : "+ Adiciones"}
                    </Button>
                  : null}
                {item.showSauces && sauces.length > 0
                  ? <Button size="xs" variant="ghost" colorPalette="green" onClick={() => onEditSauces(item.key)}>
                      {item.sauces.length > 0 ? sauces.filter((s) => item.sauces.includes(s.id)).map((s) => s.name).join(", ") : "+ Salsas"}
                    </Button>
                  : null}
                {item.children.map((child) => (
                  <Box key={child.productId} pl="2" mt="1" borderLeftWidth="2px" borderColor="gray.300">
                    <Text fontSize="xs" color="gray.600">- {child.quantity > 1 ? `${child.quantity}x ` : ""}{child.name}{child.selectedOption ? ` [${child.selectedOption}]` : ""}</Text>
                    {child.showAdditions
                      ? <Button size="xs" variant="ghost" colorPalette="purple" onClick={() => onEditAdditions(item.key, child.productId)}>
                          {Object.values(child.additions).some((q) => q > 0)
                            ? additions.filter((a) => (child.additions[a.id] ?? 0) > 0).map((a) => `${child.additions[a.id]}x ${a.name}`).join(", ")
                            : "+ Adiciones"}
                        </Button>
                      : null}
                    {child.showSauces && sauces.length > 0
                      ? <Button size="xs" variant="ghost" colorPalette="green" onClick={() => onEditSauces(item.key, child.productId)}>
                          {child.sauces.length > 0 ? sauces.filter((s) => child.sauces.includes(s.id)).map((s) => s.name).join(", ") : "+ Salsas"}
                        </Button>
                      : null}
                    {child.options.length > 0
                      ? <Button size="xs" variant="ghost" colorPalette="orange" onClick={() => onEditOption(item.key, child.productId)}>
                          Opcion: {child.selectedOption ?? "—"}
                        </Button>
                      : null}
                  </Box>
                ))}
              </Box>
            ))}
          </Box>
        )}

      <Box px="4" py="3" borderTopWidth="1px" borderColor="gray.200" bg="white">
        <Flex justify="space-between" align="center" mb="3">
          <Text fontSize="sm" fontWeight="semibold" color="gray.600">Total</Text>
          <Text fontSize="lg" fontWeight="bold" color="purple.700">{money(total)}</Text>
        </Flex>
        <Button w="full" colorPalette="purple" disabled={!items.length} onClick={onCheckout}>Cobrar</Button>
      </Box>
    </Flex>
  );
}

// ---------------------------------------------------------------------------
// WebPosContent — panel principal cuando el catalogo esta cargado
// ---------------------------------------------------------------------------
function WebPosContent({ categories, products, combos, additions, sauces, maxSauces }: {
  categories: PosCategory[];
  products: PosProduct[];
  combos: PosCombo[];
  additions: PosAddition[];
  sauces: PosSauce[];
  maxSauces: number;
}) {
  const [selected, setSelected] = useState<SelectedCategory>("all");
  const [search, setSearch] = useState("");
  const [cart, setCart] = useState<CartItem[]>([]);
  const [stockMap, setStockMap] = useState<Map<string, number>>(() => {
    const m = new Map<string, number>();
    for (const p of products) { if (p.stock !== null) m.set(p.id, p.stock); }
    return m;
  });

  const [pending, setPending] = useState<PendingStep | null>(null);
  const pendingCartItem = useRef<CartItem | null>(null);
  const [editTarget, setEditTarget] = useState<{ key: string; childId?: string; mode: "additions" | "sauces" | "option" } | null>(null);
  const [cartOpen, setCartOpen] = useState(false);
  const [checkoutOpen, setCheckoutOpen] = useState(false);
  const [deliveryTypes, setDeliveryTypes] = useState<DeliveryType[]>([]);
  useEffect(() => {
    void apiFetch<DeliveryType[]>("/api/v1/config/delivery-types").then(setDeliveryTypes).catch(() => setDeliveryTypes([]));
  }, []);

  const hasCombos = combos.length > 0;

  // Filtrar productos por categoría seleccionada
  const filteredProducts = useMemo(() => {
    if (selected === "combos") return [];
    if (selected === "all") return products;
    return products.filter((p) => p.categoryId === selected);
  }, [products, selected]);

  const filteredCombos = useMemo(() => {
    if (selected !== "combos" && selected !== "all") return [];
    return combos;
  }, [combos, selected]);

  const productItems = useMemo(() => filterItems(filteredProducts, search), [filteredProducts, search]);
  const comboItems = useMemo(() => filterItems(search.trim() ? combos : filteredCombos, search), [combos, filteredCombos, search]);

  const cartTotal = cart.reduce((total, item) => total + (item.price + itemExtras(item, additions)) * item.quantity, 0);

  // --------- flujo de agregar ---------

  function startFlow(item: PosGridItem) {
    let empty = false;
    if (item.kind === "product") {
      const s = stockMap.has(item.id) ? stockMap.get(item.id)! : item.stock;
      empty = s !== null && s <= 0;
    } else {
      empty = item.items.some((child) => {
        const s = stockMap.has(child.productId) ? stockMap.get(child.productId)! : null;
        return s !== null && s <= 0;
      });
    }
    if (empty) { setPending({ type: "stockConfirm", item }); return; }
    beginItem(item);
  }

  function beginItem(item: PosGridItem) {
    if (item.kind === "product") {
      const ci: CartItem = {
        key: `product:${item.id}:${Date.now()}`,
        name: item.name,
        price: item.price,
        quantity: 1,
        kind: "product",
        note: "",
        showAdditions: item.showAdditions,
        showSauces: item.showSauces,
        additions: {},
        sauces: [],
        options: item.options,
        selectedOption: item.options.length > 0 ? item.options[0] : null,
        categoryName: item.categoryName,
        children: [],
        skippedSupplies: [],
        askSupplies: [],
      };
      pendingCartItem.current = ci;

      if (item.options.length > 0) {
        setPending({ type: "option", item, childId: "", options: item.options });
      } else if (item.showAdditions && additions.length > 0) {
        setPending({ type: "additions", item });
      } else if (item.showSauces && sauces.length > 0) {
        setPending({ type: "sauces", item });
      } else {
        commitItem(ci, item);
      }
    } else {
      const children: CartChild[] = item.items.map((child) => ({
        productId: child.productId,
        name: child.name,
        quantity: child.quantity,
        showAdditions: child.showAdditions,
        showSauces: child.showSauces,
        additions: {},
        sauces: [],
        options: child.options,
        selectedOption: child.options.length > 0 ? child.options[0] : null,
        skippedSupplies: [],
      }));
      const ci: CartItem = {
        key: `combo:${item.id}:${Date.now()}`,
        name: item.name,
        price: item.price,
        quantity: 1,
        kind: "combo",
        note: "",
        showAdditions: false,
        showSauces: false,
        additions: {},
        sauces: [],
        options: [],
        selectedOption: null,
        categoryName: null,
        children,
        skippedSupplies: [],
        askSupplies: [],
      };
      pendingCartItem.current = ci;
      const firstWithOptions = children.findIndex((c) => c.options.length > 0);
      if (firstWithOptions >= 0) {
        const child = children[firstWithOptions];
        setPending({ type: "option", item, childId: child.productId, options: child.options });
      } else {
        continueComboAfterOptions(item as PosGridItem & { kind: "combo" }, ci);
      }
    }
  }

  function continueComboAfterOptions(item: PosGridItem & { kind: "combo" }, ci: CartItem) {
    const addByChild = new Map<string, Record<string, number>>();
    for (const c of ci.children) addByChild.set(c.productId, {});
    const firstIdx = ci.children.findIndex((c) =>
      (c.showAdditions && additions.length > 0) || (c.showSauces && sauces.length > 0)
    );
    if (firstIdx >= 0) {
      setPending({ type: "comboChildStep", item, childIdx: firstIdx, additionsByChild: addByChild });
    } else {
      commitItem(ci, item);
    }
  }

  function commitItem(ci: CartItem, item: PosGridItem) {
    setStockMap((prev) => {
      const next = new Map(prev);
      if (item.kind === "product" && next.has(item.id)) {
        next.set(item.id, Math.max(0, next.get(item.id)! - 1));
      } else if (item.kind === "combo") {
        for (const child of item.items) {
          if (next.has(child.productId)) next.set(child.productId, Math.max(0, next.get(child.productId)! - child.quantity));
        }
      }
      return next;
    });
    setCart((prev) => [...prev, ci]);
    setPending(null);
    pendingCartItem.current = null;
  }

  function cancelFlow() { setPending(null); pendingCartItem.current = null; resetFlowState(); }

  // --------- handlers de pasos ---------

  function handleOptionConfirm(option: string) {
    if (!pendingCartItem.current || !pending || pending.type !== "option") return;
    const p = pending;
    if (p.childId) {
      pendingCartItem.current = {
        ...pendingCartItem.current,
        children: pendingCartItem.current.children.map((c) =>
          c.productId === p.childId ? { ...c, selectedOption: option } : c,
        ),
      };
      const currentIdx = pendingCartItem.current.children.findIndex((c) => c.productId === p.childId);
      const nextWithOptions = pendingCartItem.current.children.findIndex((c, i) => i > currentIdx && c.options.length > 0);
      if (nextWithOptions >= 0) {
        const nextChild = pendingCartItem.current.children[nextWithOptions];
        setPending({ type: "option", item: p.item, childId: nextChild.productId, options: nextChild.options });
      } else {
        continueComboAfterOptions(p.item as PosGridItem & { kind: "combo" }, pendingCartItem.current);
      }
    } else {
      // opcion de producto normal
      pendingCartItem.current = { ...pendingCartItem.current, selectedOption: option };
      const item = p.item as PosGridItem & { kind: "product" };
      if (item.showAdditions && additions.length > 0) {
        setPending({ type: "additions", item });
      } else if (item.showSauces && sauces.length > 0) {
        setPending({ type: "sauces", item });
      } else {
        commitItem(pendingCartItem.current, item);
      }
    }
  }

  function handleAdditionsDone() {
    if (!pendingCartItem.current || !pending || pending.type !== "additions") return;
    const item = pending.item;
    if (item.showSauces && sauces.length > 0) {
      setPending({ type: "sauces", item });
    } else {
      commitItem(pendingCartItem.current, item);
    }
  }

  function handleSaucesDone() {
    if (!pendingCartItem.current || !pending || pending.type !== "sauces") return;
    commitItem(pendingCartItem.current, pending.item);
  }

  function handleComboChildStepDone() {
    if (!pendingCartItem.current || !pending || pending.type !== "comboChildStep") return;
    const p = pending;
    // Aplicar adiciones acumuladas
    pendingCartItem.current = {
      ...pendingCartItem.current,
      children: pendingCartItem.current.children.map((c, i) =>
        i === p.childIdx ? { ...c, additions: p.additionsByChild.get(c.productId) ?? {} } : c,
      ),
    };
    const nextIdx = pendingCartItem.current.children.findIndex((c, i) =>
      i > p.childIdx && ((c.showAdditions && additions.length > 0) || (c.showSauces && sauces.length > 0))
    );
    if (nextIdx >= 0) {
      setPending({ ...p, childIdx: nextIdx });
    } else {
      commitItem(pendingCartItem.current, p.item);
    }
  }

  // --------- edicion desde carrito ---------

  function applyEditAddition(id: string, delta: number) {
    if (!editTarget) return;
    setCart((prev) => prev.map((item) => {
      if (item.key !== editTarget.key) return item;
      if (editTarget.childId) {
        return { ...item, children: item.children.map((c) => c.productId !== editTarget.childId ? c : { ...c, additions: { ...c.additions, [id]: Math.max(0, (c.additions[id] ?? 0) + delta) } }) };
      }
      return { ...item, additions: { ...item.additions, [id]: Math.max(0, (item.additions[id] ?? 0) + delta) } };
    }));
  }

  function applyEditSauce(id: string) {
    if (!editTarget) return;
    setCart((prev) => prev.map((item) => {
      if (item.key !== editTarget.key) return item;
      if (editTarget.childId) {
        return { ...item, children: item.children.map((c) => {
          if (c.productId !== editTarget.childId) return c;
          const has = c.sauces.includes(id);
          if (!has && c.sauces.length >= maxSauces) return c;
          return { ...c, sauces: has ? c.sauces.filter((s) => s !== id) : [...c.sauces, id] };
        }) };
      }
      const has = item.sauces.includes(id);
      if (!has && item.sauces.length >= maxSauces) return item;
      return { ...item, sauces: has ? item.sauces.filter((s) => s !== id) : [...item.sauces, id] };
    }));
  }

  function applyEditOption(option: string) {
    if (!editTarget) return;
    setCart((prev) => prev.map((item) => {
      if (item.key !== editTarget.key) return item;
      if (editTarget.childId) {
        return { ...item, children: item.children.map((c) => c.productId !== editTarget.childId ? c : { ...c, selectedOption: option }) };
      }
      return { ...item, selectedOption: option };
    }));
    setEditTarget(null);
  }

  const editItem = editTarget ? cart.find((i) => i.key === editTarget.key) : null;
  const editChild = editItem && editTarget?.childId ? editItem.children.find((c) => c.productId === editTarget.childId) : null;
  const editAdditions = editChild?.additions ?? editItem?.additions ?? {};
  const editSauces = editChild?.sauces ?? editItem?.sauces ?? [];
  const editOptions = editChild?.options ?? editItem?.options ?? [];
  const editSelectedOption = editChild?.selectedOption ?? editItem?.selectedOption ?? null;
  const editName = editChild ? editChild.name : (editItem?.name ?? "");

  // Adiciones y salsas temporales durante el flujo de agregar
  // Se guardan en refs para evitar re-renders y se pasan via handlers
  const flowAdditionQtyRef = useRef<Record<string, number>>({});
  const flowSaucesRef = useRef<string[]>([]);
  // Contador para forzar re-render de los modales cuando cambian los valores
  const [flowTick, setFlowTick] = useState(0);

  const flowAdditionQty = flowAdditionQtyRef.current;
  const flowSauces = flowSaucesRef.current;

  function resetFlowState() {
    flowAdditionQtyRef.current = {};
    flowSaucesRef.current = [];
    setFlowTick((n) => n + 1);
  }

  function handleFlowAdditionChange(id: string, delta: number) {
    flowAdditionQtyRef.current = { ...flowAdditionQtyRef.current, [id]: Math.max(0, (flowAdditionQtyRef.current[id] ?? 0) + delta) };
    setFlowTick((n) => n + 1);
  }

  function handleFlowSauceToggle(id: string) {
    const prev = flowSaucesRef.current;
    const has = prev.includes(id);
    if (!has && prev.length >= maxSauces) return;
    flowSaucesRef.current = has ? prev.filter((s) => s !== id) : [...prev, id];
    setFlowTick((n) => n + 1);
  }

  function confirmFlowAdditions() {
    if (!pendingCartItem.current) return;
    pendingCartItem.current = { ...pendingCartItem.current, additions: flowAdditionQtyRef.current };
    resetFlowState();
    handleAdditionsDone();
  }

  function confirmFlowSauces() {
    if (!pendingCartItem.current) return;
    pendingCartItem.current = { ...pendingCartItem.current, sauces: flowSaucesRef.current };
    resetFlowState();
    handleSaucesDone();
  }

  void flowTick; // used to trigger re-render

  const cartHandlers = {
    onRemove: (key: string) => setCart((prev) => prev.filter((i) => i.key !== key)),
    onClone: (key: string) => setCart((prev) => {
      const src = prev.find((i) => i.key === key);
      if (!src) return prev;
      const originalId = src.key.split(":")[1] ?? "";
      return [...prev, { ...src, key: `${src.kind}:${originalId}:${Date.now()}` }];
    }),
    onEditAdditions: (key: string, childId?: string) => setEditTarget({ key, childId, mode: "additions" }),
    onEditSauces: (key: string, childId?: string) => setEditTarget({ key, childId, mode: "sauces" }),
    onEditOption: (key: string, childId?: string) => setEditTarget({ key, childId, mode: "option" }),
    onCheckout: () => setCheckoutOpen(true),
  };

  const totalItems = cart.reduce((n, i) => n + i.quantity, 0);

  return (
    <Flex h="full" minH="0" position="relative">
      {/* Izquierda: catálogo — full width en móvil, flex:1 en desktop */}
      <Flex direction="column" flex="1" minW="0" minH="0" p={{ base: "3", md: "5" }} pr={{ base: "3", md: "3" }}>
        <CategoryBar categories={categories} selected={selected} hasCombos={hasCombos} onSelect={setSelected} />
        <Box mt="4">
          <SearchInput placeholder="Buscar producto..." value={search} onChange={setSearch} />
        </Box>
        <ProductGrid
          products={productItems}
          combos={comboItems}
          loading={false}
          stockMap={stockMap}
          onAdd={startFlow}
        />
        {/* Espacio inferior para que el botón flotante no tape el último producto en móvil */}
        <Box display={{ base: "block", md: "none" }} h="120px" flexShrink="0" />
      </Flex>

      {/* Carrito lateral — solo visible en md+ */}
      <Flex display={{ base: "none", md: "flex" }} h="full" minH="0">
        <WebCartPanel
          items={cart}
          additions={additions}
          sauces={sauces}
          total={cartTotal}
          {...cartHandlers}
        />
      </Flex>

      {/* Botón flotante "Ver pedido" — solo en móvil */}
      {totalItems > 0 ? (
        <Flex
          display={{ base: "flex", md: "none" }}
          position="fixed"
          style={{ bottom: "calc(56px + 12px)", left: "50%", transform: "translateX(-50%)" }}
          zIndex="20"
          align="center"
          gap="2"
        >
          <Button
            colorPalette="purple"
            size="lg"
            borderRadius="full"
            boxShadow="lg"
            onClick={() => setCartOpen(true)}
          >
            <ShoppingCart size={18} />
            Ver pedido ({totalItems}) · {money(cartTotal)}
          </Button>
        </Flex>
      ) : null}

      {/* Drawer del carrito en móvil */}
      {cartOpen ? (
        <Flex
          display={{ base: "flex", md: "none" }}
          position="fixed"
          inset="0"
          zIndex="modal"
          direction="column"
          bg="white"
        >
          <Flex px="4" py="3" align="center" gap="2" borderBottomWidth="1px" borderColor="gray.200">
            <Heading size="sm" flex="1">Pedido actual</Heading>
            <Button size="sm" variant="ghost" onClick={() => setCartOpen(false)}><X size={18} /></Button>
          </Flex>
          <Box flex="1" minH="0" overflow="hidden" display="flex" flexDirection="column">
            <WebCartPanel
              items={cart}
              additions={additions}
              sauces={sauces}
              total={cartTotal}
              {...cartHandlers}
              fullHeight
            />
          </Box>
        </Flex>
      ) : null}

      {/* Flujo: sin stock */}
      {pending?.type === "stockConfirm" ? (
        <StockConfirmDialog name={pending.item.name} onCancel={cancelFlow} onConfirm={() => { setPending(null); beginItem((pending as { type: "stockConfirm"; item: PosGridItem }).item); }} />
      ) : null}

      {/* Flujo: opciones (producto o hijo de combo) */}
      {pending?.type === "option" ? (
        <OptionModal
          name={pending.childId
            ? `${pending.item.name} — ${pendingCartItem.current?.children.find((c) => c.productId === pending.childId)?.name ?? ""}`
            : pending.item.name}
          options={pending.options}
          selected={pending.childId
            ? (pendingCartItem.current?.children.find((c) => c.productId === pending.childId)?.selectedOption ?? null)
            : (pendingCartItem.current?.selectedOption ?? null)}
          onClose={cancelFlow}
          onConfirm={handleOptionConfirm}
        />
      ) : null}

      {/* Flujo: adiciones de producto */}
      {pending?.type === "additions" ? (
        <AdditionsModal
          name={pending.item.name}
          additions={additions}
          quantities={flowAdditionQty}
          onClose={cancelFlow}
          onChange={handleFlowAdditionChange}
          onConfirm={confirmFlowAdditions}
          confirmLabel="Continuar"
        />
      ) : null}

      {/* Flujo: salsas de producto */}
      {pending?.type === "sauces" ? (
        <SaucesModal
          name={pending.item.name}
          sauces={sauces}
          maxSauces={maxSauces}
          selected={flowSauces}
          onClose={cancelFlow}
          onToggle={handleFlowSauceToggle}
          onConfirm={confirmFlowSauces}
          confirmLabel="Agregar"
        />
      ) : null}

      {/* Flujo: combo child step */}
      {pending?.type === "comboChildStep" && pendingCartItem.current ? (() => {
        const child = pendingCartItem.current.children[pending.childIdx];
        const additionQty = pending.additionsByChild.get(child.productId) ?? {};
        return child.showAdditions && additions.length > 0 ? (
          <AdditionsModal
            name={`${pending.item.name} — ${child.name}`}
            additions={additions}
            quantities={additionQty}
            onClose={cancelFlow}
            onChange={(id, delta) => {
              setPending((prev) => {
                if (!prev || prev.type !== "comboChildStep") return prev;
                const next = new Map(prev.additionsByChild);
                const cur = next.get(child.productId) ?? {};
                next.set(child.productId, { ...cur, [id]: Math.max(0, (cur[id] ?? 0) + delta) });
                return { ...prev, additionsByChild: next };
              });
            }}
            onConfirm={handleComboChildStepDone}
            confirmLabel={pendingCartItem.current.children.findIndex((c, i) => i > pending.childIdx && ((c.showAdditions && additions.length > 0) || (c.showSauces && sauces.length > 0))) >= 0 ? "Siguiente" : "Agregar"}
          />
        ) : child.showSauces && sauces.length > 0 ? (
          <SaucesModal
            name={`${pending.item.name} — ${child.name}`}
            sauces={sauces}
            maxSauces={maxSauces}
            selected={child.sauces}
            onClose={cancelFlow}
            onToggle={(id) => {
              if (!pendingCartItem.current) return;
              const ci = pendingCartItem.current;
              const ch = ci.children[pending.childIdx];
              const has = ch.sauces.includes(id);
              if (!has && ch.sauces.length >= maxSauces) return;
              pendingCartItem.current = { ...ci, children: ci.children.map((c, i) => i === pending.childIdx ? { ...c, sauces: has ? c.sauces.filter((s) => s !== id) : [...c.sauces, id] } : c) };
              setPending({ ...pending });
            }}
            onConfirm={handleComboChildStepDone}
            confirmLabel={pendingCartItem.current.children.findIndex((c, i) => i > pending.childIdx && ((c.showAdditions && additions.length > 0) || (c.showSauces && sauces.length > 0))) >= 0 ? "Siguiente" : "Agregar"}
          />
        ) : null;
      })() : null}

      {/* Edicion de adiciones desde carrito */}
      {editTarget?.mode === "additions" && editItem ? (
        <AdditionsModal
          name={editName}
          additions={additions}
          quantities={editAdditions}
          onClose={() => setEditTarget(null)}
          onChange={applyEditAddition}
        />
      ) : null}

      {/* Edicion de salsas desde carrito */}
      {editTarget?.mode === "sauces" && editItem ? (
        <SaucesModal
          name={editName}
          sauces={sauces}
          maxSauces={maxSauces}
          selected={editSauces}
          onClose={() => setEditTarget(null)}
          onToggle={applyEditSauce}
        />
      ) : null}

      {/* Edicion de opcion desde carrito */}
      {editTarget?.mode === "option" && editItem && editOptions.length > 0 ? (
        <OptionModal
          name={editName}
          options={editOptions}
          selected={editSelectedOption}
          onClose={() => setEditTarget(null)}
          onConfirm={applyEditOption}
        />
      ) : null}

      {/* Modal de cobro Web */}
      {checkoutOpen ? (
        <CheckoutModal
          items={cart}
          additions={additions}
          sauces={sauces}
          subtotal={cartTotal}
          deliveryTypes={deliveryTypes}
          hasPrinter={false}
          bizSettings={null}
          onClose={() => setCheckoutOpen(false)}
          onConfirmed={() => { setCart([]); setCartOpen(false); setCheckoutOpen(false); }}
          onSubmitOverride={async ({ method, total, cashNum, splitCashNum, splitCardNum, splitCashGivenNum, changeCash, orderNote, selectedDelivery }) => {
            const payMethod = method === "cash" ? "CASH" : method === "card" ? "CARD" : "SPLIT";
            const saleItems = cart.flatMap((item) => {
              if (item.kind === "combo") {
                const comboSaleItemId = item.key;
                const rows = item.children.map((child) => ({
                  comboId: item.key.split(":")[1] ?? item.key,
                  comboSaleItemId,
                  productId: child.productId,
                  productName: child.name,
                  quantity: child.quantity * item.quantity,
                  unitPrice: 0,
                  subtotal: 0,
                  selectedOption: child.selectedOption ?? undefined,
                  categoryName: null,
                  additions: additions.filter((a) => (child.additions[a.id] ?? 0) > 0).map((a) => ({ additionId: a.id, additionName: a.name, price: a.price, quantity: child.additions[a.id] ?? 0 })),
                  sauces: sauces.filter((s) => child.sauces.includes(s.id)).map((s) => ({ sauceId: s.id, sauceName: s.name })),
                }));
                // fila del combo mismo (productId null: el combo no tiene producto directo)
                rows.unshift({ comboId: item.key.split(":")[1] ?? item.key, comboSaleItemId, productId: null, productName: item.name, quantity: item.quantity, unitPrice: item.price, subtotal: item.price * item.quantity, selectedOption: undefined, categoryName: null, additions: [], sauces: [] });
                return rows;
              }
              const pid = item.key.split(":")[1] ?? item.key;
              return [{
                productId: pid,
                productName: item.name,
                quantity: item.quantity,
                unitPrice: item.price,
                subtotal: item.price * item.quantity,
                selectedOption: item.selectedOption ?? undefined,
                notes: item.note || undefined,
                categoryName: item.categoryName ?? undefined,
                additions: additions.filter((a) => (item.additions[a.id] ?? 0) > 0).map((a) => ({ additionId: a.id, additionName: a.name, price: a.price, quantity: item.additions[a.id] ?? 0 })),
                sauces: sauces.filter((s) => item.sauces.includes(s.id)).map((s) => ({ sauceId: s.id, sauceName: s.name })),
              }];
            });
            const result = await apiFetch<{ id: string; invoiceNumber: string; changeGiven: number }>("/api/v1/sales", {
              method: "POST",
              body: {
                paymentMethod: payMethod,
                total,
                cashGiven: method !== "card" ? (method === "cash" ? cashNum : splitCashGivenNum) : undefined,
                cashAmount: method === "split" ? splitCashNum : undefined,
                cardAmount: method === "split" ? splitCardNum : undefined,
                deliveryTypeId: selectedDelivery?.id,
                isDelivery: !!selectedDelivery,
                deliveryFee: selectedDelivery?.price,
                notes: orderNote || undefined,
                items: saleItems,
              },
            });
            notify.success(`Factura #${result.invoiceNumber}`, result.changeGiven > 0 ? `Cambio: ${money(result.changeGiven)}` : undefined);
          }}
        />
      ) : null}
    </Flex>
  );
}

// ---------------------------------------------------------------------------
// WebPosScreen — punto de entrada
// ---------------------------------------------------------------------------
export function WebPosScreen() {
  const { state, reload } = useCatalog();

  if (state.status === "loading") {
    return (
      <Flex h="full" align="center" justify="center">
        <Spinner color="#6366f1" />
      </Flex>
    );
  }

  if (state.status === "error") {
    return (
      <Flex h="full" direction="column" align="center" justify="center" gap="4" p="8">
        <Text color="gray.500">{state.message}</Text>
        <Button size="sm" colorPalette="purple" onClick={() => void reload()}>Reintentar</Button>
      </Flex>
    );
  }

  return (
    <WebPosContent
      categories={state.categories}
      products={state.products}
      combos={state.combos}
      additions={state.additions}
      sauces={state.sauces}
      maxSauces={state.maxSauces}
    />
  );
}
