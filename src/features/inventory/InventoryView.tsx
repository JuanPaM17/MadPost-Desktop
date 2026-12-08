import { Badge, Box, Button, Checkbox, Flex, Grid, Heading, Input, Stack, Table, Text } from "@chakra-ui/react";
import { Check, Download, Filter, Pencil, Plus, Trash2, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { AppTabs } from "../../components/ui/AppTabs";
import { PaginationControls } from "../../components/ui/PaginationControls";
import { SearchInput } from "../../components/ui/SearchInput";
import { normalize } from "../pos/ProductCatalog";
import { ScrollableSelect } from "../../components/ui/ScrollableSelect";
import { notify } from "../../components/ui/AppToaster";
import { sessionContext } from "../../core/session/SessionContext";
import { excelService } from "../export/ExcelService";
import { cashRegisterService, type CashSession } from "../cashregister/CashRegisterService";
import { inventoryService, inventoryTypeLabel, type AdditionStock, type DirectStockProduct, type InventoryItemType, type InventorySummaryRow, type LinkedProduct, type StockAdjustmentItem, type StockLog, type Supply } from "./InventoryService";

export function InventoryView({ initialLowStock = false }: { initialLowStock?: boolean }) {
  const [activeTab, setActiveTab] = useState("supplies");
  const canAdjust = sessionContext.hasPermission("inventory.adjust");
  const canManageSupplies = sessionContext.hasPermission("inventory.supplies_manage");
  return <AppTabs defaultValue="supplies" onValueChange={setActiveTab} tabs={[{ value: "supplies", label: "Insumos", content: <SuppliesTab canAdjust={canAdjust} canManage={canManageSupplies} initialLowStock={initialLowStock} /> }, { value: "direct-stock", label: "Stock Directo", content: <DirectStockTab canAdjust={canAdjust} /> }, { value: "additions", label: "Adiciones", content: <AdditionStockTab canAdjust={canAdjust} /> }, { value: "history", label: "Historial", content: <StockHistoryTab enabled={activeTab === "history"} /> }]} />;
}

function InventoryPlaceholder({ title }: { title: string }) { return <Flex h="360px" align="center" justify="center"><Text color="gray.500" fontSize="lg">{title}</Text></Flex>; }

function SuppliesTab({ canAdjust, canManage, initialLowStock }: { canAdjust: boolean; canManage: boolean; initialLowStock: boolean }) { const [items, setItems] = useState<Supply[]>([]); const [search, setSearch] = useState(""); const [onlyLowStock, setOnlyLowStock] = useState(initialLowStock); const [page, setPage] = useState(1); const [pageSize, setPageSize] = useState(10); const [loading, setLoading] = useState(true); const [editing, setEditing] = useState<Supply | null | undefined>(undefined); const [adjusting, setAdjusting] = useState<StockAdjustmentItem | null>(null); const [deleting, setDeleting] = useState<{ supply: Supply; products: LinkedProduct[] } | null>(null); const [historyItem, setHistoryItem] = useState<{ id: string; name: string } | null>(null); const filtered = useMemo(() => { const query = normalize(search.trim()); return items.filter((item) => (!query || normalize(item.name).includes(query) || normalize(item.unit).includes(query)) && (!onlyLowStock || item.stock <= item.lowStockThreshold)); }, [items, search, onlyLowStock]); const pageItems = pageSize ? filtered.slice((page - 1) * pageSize, page * pageSize) : filtered; const hasActions = canAdjust || canManage; useEffect(() => { void load(); }, []); async function load() { setLoading(true); try { setItems(await inventoryService.listSupplies()); } catch { notify.error("No fue posible cargar los insumos."); } finally { setLoading(false); } } async function requestDelete(supply: Supply) { try { setDeleting({ supply, products: await inventoryService.listLinkedProducts(supply.id) }); } catch { notify.error("No fue posible validar los productos vinculados."); } } async function remove() { if (!deleting) return; try { await inventoryService.deleteSupply(deleting.supply); setDeleting(null); await load(); notify.success(`Insumo eliminado: ${deleting.supply.name}`); } catch { notify.error("No fue posible eliminar el insumo."); } } return <Box w="full" maxW="1280px" mx="auto"><Text mb="5" color="gray.600">Insumos compartidos: recursos consumidos por multiples productos.</Text><Flex gap="3" wrap="wrap" mb="5"><SearchInput flex="1" minW={{ base: "full", md: "240px" }} placeholder="Buscar insumo..." value={search} onChange={(v) => { setSearch(v); setPage(1); }} /><Button variant={onlyLowStock ? "solid" : "outline"} colorPalette={onlyLowStock ? "orange" : "gray"} onClick={() => { setOnlyLowStock((v) => !v); setPage(1); }}>Stock bajo</Button>{canManage ? <Button colorPalette="purple" onClick={() => setEditing(null)}><Plus size={18} />Agregar insumo</Button> : null}</Flex><Box bg="white" borderWidth="1px" borderColor="gray.200" borderRadius="md" overflow="hidden"><Box overflowX="auto"><Table.Root size="sm" minW="900px"><Table.Header><Table.Row><Table.ColumnHeader>Insumo</Table.ColumnHeader><Table.ColumnHeader w="130px">Unidad</Table.ColumnHeader><Table.ColumnHeader w="140px">Stock actual</Table.ColumnHeader><Table.ColumnHeader w="140px">Umbral alerta</Table.ColumnHeader><Table.ColumnHeader w={hasActions ? "370px" : "160px"} textAlign="right">Acciones</Table.ColumnHeader></Table.Row></Table.Header><Table.Body>{pageItems.map((item) => <Table.Row key={item.id} bg={item.stock <= item.lowStockThreshold ? "orange.50" : undefined}><Table.Cell fontWeight="semibold">{item.name}</Table.Cell><Table.Cell>{item.unit}</Table.Cell><Table.Cell>{formatStock(item.stock)}</Table.Cell><Table.Cell>{formatStock(item.lowStockThreshold)}</Table.Cell><Table.Cell textAlign="right"><Flex justify="end" gap="2">{canAdjust ? <Button size="sm" variant="outline" onClick={() => setAdjusting({ id: item.id, name: item.name, stock: item.stock, unit: item.unit, itemType: "SUPPLY" })}><Pencil size={16} />Ajustar stock</Button> : null}<Button size="sm" variant="outline" colorPalette="purple" onClick={() => setHistoryItem({ id: item.id, name: item.name })}>Historial</Button>{canManage ? <><Button size="sm" variant="outline" onClick={() => setEditing(item)}><Pencil size={16} />Editar</Button><Button size="sm" variant="outline" colorPalette="red" onClick={() => void requestDelete(item)}><Trash2 size={16} />Eliminar</Button></> : null}</Flex></Table.Cell></Table.Row>)}{loading ? <SupplyEmpty message="Cargando insumos..." cols={5} /> : null}{!loading && !pageItems.length ? <SupplyEmpty message="No hay insumos para mostrar." cols={5} /> : null}</Table.Body></Table.Root></Box><PaginationControls total={filtered.length} page={page} pageSize={pageSize} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1); }} /></Box>{editing !== undefined ? <SupplyDialog supply={editing} onClose={() => setEditing(undefined)} onSaved={async (supply) => { setEditing(undefined); await load(); notify.success(`${editing ? "Insumo guardado" : "Insumo creado"}: ${supply.name}`); }} /> : null}{adjusting ? <AdjustStockDialog item={adjusting} onClose={() => setAdjusting(null)} onAdjusted={async () => { setAdjusting(null); await load(); }} /> : null}{deleting ? <DeleteSupplyDialog supply={deleting.supply} products={deleting.products} onClose={() => setDeleting(null)} onConfirm={() => void remove()} /> : null}{historyItem ? <ItemHistoryModal itemId={historyItem.id} itemType="SUPPLY" itemName={historyItem.name} onClose={() => setHistoryItem(null)} /> : null}</Box>; }
function ItemHistoryModal({ itemId, itemType, itemName, onClose }: { itemId: string; itemType: InventoryItemType; itemName: string; onClose: () => void }) {
  const [logs, setLogs] = useState<StockLog[]>([]);
  const [loading, setLoading] = useState(true);
  const [sessions, setSessions] = useState<CashSession[]>([]);
  const [sessionId, setSessionId] = useState("");
  const [dateFrom, setDateFrom] = useState("");
  const [dateTo, setDateTo] = useState("");
  const [dateError, setDateError] = useState("");
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(10);

  useEffect(() => {
    void cashRegisterService.listSessions().then((all) => {
      setSessions(all);
      const open = all.find((s) => !s.closedAt);
      if (open) {
        const range = sessionToDateRange(open);
        setSessionId(open.id);
        setDateFrom(range.dateFrom);
        setDateTo(range.dateTo);
        void loadLogs({ dateFrom: range.dateFrom, dateTo: range.dateTo });
      } else {
        void loadLogs({});
      }
    }).catch(() => { void loadLogs({}); });
  }, []);

  async function loadLogs(filters: { dateFrom?: string; dateTo?: string }) {
    setLoading(true);
    try {
      const result = await inventoryService.listStockLogs({ itemId, itemType, dateFrom: filters.dateFrom, dateTo: filters.dateTo });
      setLogs(result);
      setPage(1);
    } finally {
      setLoading(false);
    }
  }

  function handleSessionChange(id: string) {
    setSessionId(id);
    setDateError("");
    if (id) {
      const s = sessions.find((x) => x.id === id);
      if (s) {
        const range = sessionToDateRange(s);
        setDateFrom(range.dateFrom);
        setDateTo(range.dateTo);
        void loadLogs({ dateFrom: range.dateFrom, dateTo: range.dateTo });
      }
    } else {
      setDateFrom(""); setDateTo("");
      void loadLogs({});
    }
  }

  function applyDates() {
    if (dateTo && dateFrom && dateTo < dateFrom) { setDateError("La fecha final no puede ser anterior a la inicial."); return; }
    setDateError("");
    void loadLogs({ dateFrom: dateFrom || undefined, dateTo: dateTo || undefined });
  }

  function clearFilters() {
    setSessionId(""); setDateFrom(""); setDateTo(""); setDateError("");
    void loadLogs({});
  }

  const pageItems = pageSize ? logs.slice((page - 1) * pageSize, page * pageSize) : logs;
  const activeSession = sessions.find((s) => s.id === sessionId) ?? null;
  const filterLabels = [activeSession ? `Caja: ${sessionLabel(activeSession)}` : null, !activeSession && dateFrom ? `Desde: ${formatDay(dateFrom)}` : null, !activeSession && dateTo ? `Hasta: ${formatDay(dateTo)}` : null].filter((l): l is string => Boolean(l));
  const typeLabel = itemType === "SUPPLY" ? "Insumo" : itemType === "PRODUCT" ? "Producto" : "Adicion";
  const sessionOptions = [{ value: "ALL", label: "Todas las cajas" }, ...sessions.map((s) => ({ value: s.id, label: sessionLabel(s) }))];

  return (
    <Flex position="fixed" zIndex="modal" inset="0" bg="blackAlpha.500" align="center" justify="center" p="4">
      <Flex w="full" maxW="900px" maxH="calc(100vh - 32px)" direction="column" bg="white" borderRadius="md" boxShadow="2xl" overflow="hidden">
        <Flex px="6" pt="5" pb="4" align="center" justify="space-between" borderBottomWidth="1px" borderColor="gray.100" flexShrink="0">
          <Box>
            <Heading size="md">Historial de movimientos</Heading>
            <Text mt="1" color="gray.500" fontSize="sm">{typeLabel}: {itemName}</Text>
          </Box>
          <Button size="sm" variant="ghost" onClick={onClose}><X size={18} /></Button>
        </Flex>
        <Box px="6" pt="4" pb="4" borderBottomWidth="1px" borderColor="gray.100" flexShrink="0">
          <Grid templateColumns={{ base: "1fr", md: "1fr auto auto auto" }} gap="3" alignItems="flex-end">
            <Box>
              <Text mb="1" fontSize="xs" fontWeight="semibold" color="gray.600">Caja</Text>
              <ScrollableSelect placement="bottom" value={sessionId || "ALL"} placeholder="Todas las cajas" options={sessionOptions} onValueChange={(v) => handleSessionChange(v === "ALL" ? "" : v)} />
            </Box>
            <Box>
              <Text mb="1" fontSize="xs" fontWeight="semibold" color="gray.600">Desde</Text>
              <Input type="date" size="sm" value={dateFrom} onChange={(e) => { setDateFrom(e.target.value); setSessionId(""); setDateError(""); }} />
            </Box>
            <Box>
              <Text mb="1" fontSize="xs" fontWeight="semibold" color="gray.600">Hasta</Text>
              <Input type="date" size="sm" value={dateTo} onChange={(e) => { setDateTo(e.target.value); setSessionId(""); setDateError(""); }} />
            </Box>
            <Button size="sm" colorPalette="purple" onClick={applyDates}>Aplicar</Button>
          </Grid>
          {dateFrom && !dateTo && !sessionId ? <Text mt="2" fontSize="xs" color="purple.500">Si no se selecciona fecha hasta, se usa la fecha de hoy ({formatDay(todayIso())}).</Text> : null}
          {dateError ? <Text mt="2" fontSize="xs" color="red.600">{dateError}</Text> : null}
          {filterLabels.length ? <Flex mt="3" px="3" py="2" bg="purple.50" borderWidth="1px" borderColor="purple.100" borderRadius="md" align="center" justify="space-between" gap="3" wrap="wrap"><Text color="purple.800" fontSize="sm">Filtros activos: {filterLabels.join(" · ")}</Text><Button size="sm" variant="ghost" colorPalette="purple" onClick={clearFilters}>Limpiar filtros</Button></Flex> : null}
        </Box>
        <Box flex="1" minH="0" overflowY="auto" px="6" pt="5" pb="2">
          <Box bg="white" borderWidth="1px" borderColor="gray.200" borderRadius="md" overflow="hidden">
            <Box overflowX="auto">
              <Table.Root size="sm" minW="620px" variant="line">
                <Table.Header>
                  <Table.Row>
                    <Table.ColumnHeader w="170px">Fecha</Table.ColumnHeader>
                    <Table.ColumnHeader>Descripcion</Table.ColumnHeader>
                    <Table.ColumnHeader w="90px">Cambio</Table.ColumnHeader>
                    <Table.ColumnHeader w="90px">Antes</Table.ColumnHeader>
                    <Table.ColumnHeader w="90px">Despues</Table.ColumnHeader>
                    <Table.ColumnHeader w="80px">Razon</Table.ColumnHeader>
                  </Table.Row>
                </Table.Header>
                <Table.Body>
                  {pageItems.map((log) => (
                    <Table.Row key={log.id} bg={log.reason === "SKIP" ? "orange.50" : undefined}>
                      <Table.Cell whiteSpace="nowrap">{formatDate(log.createdAt)}</Table.Cell>
                      <Table.Cell>{log.itemName}</Table.Cell>
                      <Table.Cell color={log.delta >= 0 ? "green.600" : "red.600"} fontWeight="semibold">{formatDelta(log.delta)}</Table.Cell>
                      <Table.Cell>{formatStock(log.stockBefore)}</Table.Cell>
                      <Table.Cell>{formatStock(log.stockAfter)}</Table.Cell>
                      <Table.Cell>{log.reason === "SKIP" ? <Badge colorPalette="orange" size="sm">Skip</Badge> : null}</Table.Cell>
                    </Table.Row>
                  ))}
                  {loading ? <Table.Row><Table.Cell colSpan={6}><Text py="10" textAlign="center" color="gray.500">Cargando historial...</Text></Table.Cell></Table.Row> : null}
                  {!loading && !logs.length ? <Table.Row><Table.Cell colSpan={6}><Text py="10" textAlign="center" color="gray.500">No hay movimientos para los filtros seleccionados.</Text></Table.Cell></Table.Row> : null}
                </Table.Body>
              </Table.Root>
            </Box>
            <PaginationControls total={logs.length} page={page} pageSize={pageSize} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1); }} />
          </Box>
        </Box>
        <Box px="6" pt="2" pb="5" flexShrink="0">
          <Flex justify="flex-end">
            <Button variant="outline" onClick={onClose}>Cerrar</Button>
          </Flex>
        </Box>
      </Flex>
    </Flex>
  );
}

function SupplyEmpty({ message, cols = 5 }: { message: string; cols?: number }) { return <Table.Row><Table.Cell colSpan={cols}><Text py="10" textAlign="center" color="gray.500">{message}</Text></Table.Cell></Table.Row>; }
function SupplyDialog({ supply, onClose, onSaved }: { supply: Supply | null; onClose: () => void; onSaved: (supply: Supply) => Promise<void> }) {
  const [name, setName] = useState(supply?.name ?? "");
  const [unit, setUnit] = useState(supply?.unit ?? "unidad");
  const [stock, setStock] = useState(supply ? String(supply.stock) : "0");
  const [threshold, setThreshold] = useState(supply ? String(supply.lowStockThreshold) : "5");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [linkedProducts, setLinkedProducts] = useState<LinkedProduct[]>([]);
  const [deductMode, setDeductMode] = useState<"always" | "ask">("always");
  useEffect(() => {
    if (!supply) return;
    void inventoryService.listLinkedProducts(supply.id).then((products) => {
      setLinkedProducts(products);
      if (products.length > 0) setDeductMode(products[0].deductMode);
    }).catch(() => {});
  }, [supply]);
  async function save() { setSaving(true); setError(""); try { const result = await inventoryService.saveSupply(supply, { name, unit, initialStock: Number(stock), lowStockThreshold: Number(threshold) }); await onSaved(result); } catch (reason) { setError(reason instanceof Error ? reason.message : "No fue posible guardar el insumo."); setSaving(false); } }
  async function handleDeductModeChange(mode: "always" | "ask") {
    if (!supply) return;
    setDeductMode(mode);
    try {
      await inventoryService.setAllLinkedDeductMode(supply.id, mode);
      setLinkedProducts((prev) => prev.map((p) => ({ ...p, deductMode: mode })));
    } catch { notify.error("No fue posible actualizar el modo de descuento."); setDeductMode(mode === "ask" ? "always" : "ask"); }
  }
  return <Modal maxW="520px">
    <Heading size="md">{supply ? "Editar insumo" : "Agregar insumo"}</Heading>
    <Stack mt="5" gap="4">
      <Field label="Nombre *"><Input autoFocus value={name} onChange={(event) => setName(event.target.value)} /></Field>
      <Field label="Unidad"><Input value={unit} onChange={(event) => setUnit(event.target.value)} placeholder="unidad" /></Field>
      {!supply ? <Field label="Stock inicial"><Input inputMode="decimal" value={stock} onChange={(event) => setStock(event.target.value)} /></Field> : null}
      <Field label="Umbral de alerta"><Input inputMode="decimal" value={threshold} onChange={(event) => setThreshold(event.target.value)} /></Field>
    </Stack>
    {supply && linkedProducts.length > 0 && (
      <Box mt="5">
        <Text fontSize="sm" fontWeight="semibold" mb="1">Descuento de inventario</Text>
        <Text fontSize="xs" color="gray.500" mb="3">"Preguntar" le muestra al cajero un toggle en cada venta para decidir si este insumo se descuenta o no.</Text>
        <Flex gap="2" mb="4">
          <Button size="sm" variant={deductMode === "always" ? "solid" : "outline"} colorPalette={deductMode === "always" ? "purple" : "gray"} onClick={() => void handleDeductModeChange("always")}>Siempre descontar</Button>
          <Button size="sm" variant={deductMode === "ask" ? "solid" : "outline"} colorPalette={deductMode === "ask" ? "orange" : "gray"} onClick={() => void handleDeductModeChange("ask")}>Preguntar al cajero</Button>
        </Flex>
        <Text fontSize="xs" color="gray.500" mb="1">Productos que usan este insumo:</Text>
        <Box maxH="140px" overflowY="auto" borderWidth="1px" borderColor="gray.200" borderRadius="md" p="2">
          {linkedProducts.map((p) => <Text key={p.id} fontSize="xs" color="gray.600" py="0.5">{p.name}</Text>)}
        </Box>
      </Box>
    )}
    {error ? <Text mt="3" color="red.600" fontSize="sm">{error}</Text> : null}
    <Flex justify="end" gap="3" mt="6">
      <Button variant="outline" disabled={saving} onClick={onClose}>Cancelar</Button>
      <Button colorPalette="purple" disabled={saving} onClick={() => void save()}><Check size={17} />{saving ? "Guardando..." : "Guardar"}</Button>
    </Flex>
  </Modal>;
}
function DeleteSupplyDialog({ supply, products, onClose, onConfirm }: { supply: Supply; products: LinkedProduct[]; onClose: () => void; onConfirm: () => void }) { const [acknowledged, setAcknowledged] = useState(false); const hasProducts = products.length > 0; return <Modal maxW="540px"><Heading size="md">Eliminar insumo</Heading>{hasProducts ? <><Text mt="3" color="orange.700">Este insumo se usa en los siguientes productos. Al eliminarlo, esos productos dejaran de descontarlo del inventario.</Text><Box mt="4" maxH="180px" overflowY="auto" borderWidth="1px" borderColor="orange.200" borderRadius="md" p="3">{products.map((product) => <Text key={product.id} fontSize="sm">{product.name}</Text>)}</Box><Checkbox.Root mt="5" checked={acknowledged} onCheckedChange={(details) => setAcknowledged(details.checked === true)}><Checkbox.HiddenInput /><Checkbox.Control /><Checkbox.Label>Entiendo que los productos perderan este insumo vinculado.</Checkbox.Label></Checkbox.Root></> : <Text mt="3" color="gray.600">Eliminar el insumo "{supply.name}"? Esta accion no se puede deshacer.</Text>}<Flex justify="end" gap="3" mt="7"><Button variant="outline" onClick={onClose}>Cancelar</Button><Button colorPalette="red" disabled={hasProducts && !acknowledged} onClick={onConfirm}><Trash2 size={17} />Eliminar</Button></Flex></Modal>; }

function DirectStockTab({ canAdjust }: { canAdjust: boolean }) { const [items, setItems] = useState<DirectStockProduct[]>([]); const [search, setSearch] = useState(""); const [page, setPage] = useState(1); const [pageSize, setPageSize] = useState(10); const [loading, setLoading] = useState(true); const [adjusting, setAdjusting] = useState<StockAdjustmentItem | null>(null); const [historyItem, setHistoryItem] = useState<{ id: string; name: string } | null>(null); const filtered = useMemo(() => { const query = normalize(search.trim()); return items.filter((item) => !query || normalize(item.name).includes(query) || normalize(item.categoryName ?? "").includes(query)); }, [items, search]); const pageItems = pageSize ? filtered.slice((page - 1) * pageSize, page * pageSize) : filtered; useEffect(() => { void load(); }, []); async function load() { setLoading(true); try { setItems(await inventoryService.listProductsWithDirectStock()); } finally { setLoading(false); } } return <Box w="full" maxW="1120px" mx="auto"><Text mb="5" color="gray.600">Productos con stock propio. Para asignar stock directo a un producto, editalo en la pantalla de Productos.</Text><Box mb="5"><SearchInput maxW="360px" w="full" placeholder="Buscar producto o categoria..." value={search} onChange={(v) => { setSearch(v); setPage(1); }} /></Box><Box bg="white" borderWidth="1px" borderColor="gray.200" borderRadius="md" overflow="hidden"><Box overflowX="auto"><Table.Root size="sm" minW="720px"><Table.Header><Table.Row><Table.ColumnHeader>Producto</Table.ColumnHeader><Table.ColumnHeader w="220px">Categoria</Table.ColumnHeader><Table.ColumnHeader w="150px">Stock actual</Table.ColumnHeader><Table.ColumnHeader w={canAdjust ? "280px" : "160px"} textAlign="right">Acciones</Table.ColumnHeader></Table.Row></Table.Header><Table.Body>{pageItems.map((item) => <Table.Row key={item.id}><Table.Cell fontWeight="semibold">{item.name}</Table.Cell><Table.Cell>{item.categoryName ?? "Sin categoria"}</Table.Cell><Table.Cell>{formatStock(item.stock)}</Table.Cell><Table.Cell textAlign="right"><Flex justify="end" gap="2">{canAdjust ? <Button size="sm" variant="outline" onClick={() => setAdjusting({ id: item.id, name: item.name, stock: item.stock, itemType: "PRODUCT" })}><Pencil size={16} />Ajustar stock</Button> : null}<Button size="sm" variant="outline" colorPalette="purple" onClick={() => setHistoryItem({ id: item.id, name: item.name })}>Historial</Button></Flex></Table.Cell></Table.Row>)}{loading ? <DirectStockEmpty message="Cargando productos..." cols={4} /> : null}{!loading && !pageItems.length ? <DirectStockEmpty message="No hay productos con stock directo. Asigna stock a productos desde Productos." cols={4} /> : null}</Table.Body></Table.Root></Box><PaginationControls total={filtered.length} page={page} pageSize={pageSize} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1); }} /></Box>{adjusting ? <AdjustStockDialog item={adjusting} onClose={() => setAdjusting(null)} onAdjusted={async () => { setAdjusting(null); await load(); }} /> : null}{historyItem ? <ItemHistoryModal itemId={historyItem.id} itemType="PRODUCT" itemName={historyItem.name} onClose={() => setHistoryItem(null)} /> : null}</Box>; }
function DirectStockEmpty({ message, cols = 4 }: { message: string; cols?: number }) { return <Table.Row><Table.Cell colSpan={cols}><Text py="10" textAlign="center" color="gray.500">{message}</Text></Table.Cell></Table.Row>; }

function AdditionStockTab({ canAdjust }: { canAdjust: boolean }) { const [items, setItems] = useState<AdditionStock[]>([]); const [search, setSearch] = useState(""); const [page, setPage] = useState(1); const [pageSize, setPageSize] = useState(10); const [loading, setLoading] = useState(true); const [adjusting, setAdjusting] = useState<StockAdjustmentItem | null>(null); const [historyItem, setHistoryItem] = useState<{ id: string; name: string } | null>(null); const filtered = useMemo(() => { const query = normalize(search.trim()); return items.filter((item) => !query || normalize(item.name).includes(query)); }, [items, search]); const pageItems = pageSize ? filtered.slice((page - 1) * pageSize, page * pageSize) : filtered; useEffect(() => { void load(); }, []); async function load() { setLoading(true); try { setItems(await inventoryService.listAdditionsWithDirectStock()); } finally { setLoading(false); } } return <Box w="full" maxW="1120px" mx="auto"><Text mb="5" color="gray.600">Adiciones con stock propio. Asigna o ajusta stock desde aqui.</Text><Box mb="5"><SearchInput maxW="320px" w="full" placeholder="Buscar adicion..." value={search} onChange={(v) => { setSearch(v); setPage(1); }} /></Box><Box bg="white" borderWidth="1px" borderColor="gray.200" borderRadius="md" overflow="hidden"><Box overflowX="auto"><Table.Root size="sm" minW="600px"><Table.Header><Table.Row><Table.ColumnHeader>Adicion</Table.ColumnHeader><Table.ColumnHeader w="150px">Stock actual</Table.ColumnHeader><Table.ColumnHeader w={canAdjust ? "280px" : "160px"} textAlign="right">Acciones</Table.ColumnHeader></Table.Row></Table.Header><Table.Body>{pageItems.map((item) => <Table.Row key={item.id}><Table.Cell fontWeight="semibold">{item.name}</Table.Cell><Table.Cell>{formatStock(item.stock)}</Table.Cell><Table.Cell textAlign="right"><Flex justify="end" gap="2">{canAdjust ? <Button size="sm" variant="outline" onClick={() => setAdjusting({ id: item.id, name: item.name, stock: item.stock, itemType: "ADDITION" })}><Pencil size={16} />Ajustar stock</Button> : null}<Button size="sm" variant="outline" colorPalette="purple" onClick={() => setHistoryItem({ id: item.id, name: item.name })}>Historial</Button></Flex></Table.Cell></Table.Row>)}{loading ? <AdditionEmpty message="Cargando adiciones..." cols={3} /> : null}{!loading && !pageItems.length ? <AdditionEmpty message="No hay adiciones con stock controlado. Asigna stock a adiciones desde Productos > Adiciones." cols={3} /> : null}</Table.Body></Table.Root></Box><PaginationControls total={filtered.length} page={page} pageSize={pageSize} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1); }} /></Box>{adjusting ? <AdjustStockDialog item={adjusting} onClose={() => setAdjusting(null)} onAdjusted={async () => { setAdjusting(null); await load(); }} /> : null}{historyItem ? <ItemHistoryModal itemId={historyItem.id} itemType="ADDITION" itemName={historyItem.name} onClose={() => setHistoryItem(null)} /> : null}</Box>; }

const MODE_COLORS = { add: { active: "purple.500", bg: "purple.50", text: "purple.700" }, subtract: { active: "red.500", bg: "red.50", text: "red.700" }, replace: { active: "blue.500", bg: "blue.50", text: "blue.700" } };
function ModeBtn({ value, label, mode, onSelect }: { value: "add" | "subtract" | "replace"; label: string; mode: "add" | "subtract" | "replace"; onSelect: (v: "add" | "subtract" | "replace") => void }) {
  const c = MODE_COLORS[value];
  const active = mode === value;
  return <button type="button" style={{ flex: 1 }} onClick={() => onSelect(value)}><Box py="2" px="4" borderRadius="md" borderWidth="2px" borderColor={active ? c.active : "gray.200"} bg={active ? c.bg : "white"} color={active ? c.text : "gray.600"} fontWeight={active ? "semibold" : "normal"} fontSize="sm" cursor="pointer">{label}</Box></button>;
}

function AdjustStockDialog({ item, onClose, onAdjusted }: { item: StockAdjustmentItem; onClose: () => void; onAdjusted: () => Promise<void> }) {
  const [mode, setMode] = useState<"add" | "subtract" | "replace">("add");
  const [amount, setAmount] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);
  const itemLabel = item.itemType === "SUPPLY" ? "Insumo" : item.itemType === "PRODUCT" ? "Producto" : "Adicion";
  const parsedValue = Number(amount);
  const isNegative = amount.trim() !== "" && (parsedValue < 0 || amount.trim().startsWith("-"));
  const inputError = isNegative ? "El valor debe ser positivo." : null;
  const modeColor = mode === "subtract" ? "red" : mode === "replace" ? "blue" : "purple";
  useEffect(() => { inputRef.current?.focus(); }, [mode]);
  async function save() {
    const value = parsedValue;
    if (!Number.isFinite(value) || value <= 0) { onClose(); return; }
    const delta = mode === "subtract" ? -value : mode === "replace" ? value - item.stock : value;
    setSaving(true);
    try {
      await inventoryService.adjustStock(item, delta);
      await onAdjusted();
      const label = mode === "replace" ? `= ${formatStock(value)}` : formatDelta(delta);
      notify.success(`Stock ajustado: ${item.name} (${label}${item.unit ? ` ${item.unit}` : ""})`);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "No fue posible ajustar el stock.");
      setSaving(false);
    }
  }
  return <Modal maxW="460px">
    <Heading size="md">Ajustar stock</Heading>
    <Text mt="2" color="gray.600">{itemLabel}: {item.name} | Stock actual: {formatStock(item.stock)}{item.unit ? ` ${item.unit}` : ""}</Text>
    <Flex mt="5" gap="3">
      <ModeBtn value="add" label="Sumar" mode={mode} onSelect={setMode} />
      <ModeBtn value="subtract" label="Restar" mode={mode} onSelect={setMode} />
      <ModeBtn value="replace" label="Reemplazar" mode={mode} onSelect={setMode} />
    </Flex>
    <Box mt="4">
      <Text mb="2" fontSize="sm" fontWeight="semibold">Cantidad</Text>
      <Input
        ref={inputRef}
        inputMode="decimal"
        placeholder="Ej: 10"
        value={amount}
        borderColor={inputError ? "red.400" : undefined}
        onChange={(event) => setAmount(event.target.value)}
        onKeyDown={(event) => { if (event.key === "Enter" && !inputError) void save(); }}
      />
      {inputError ? <Text mt="1" color="red.600" fontSize="sm">{inputError}</Text> : null}
    </Box>
    {error ? <Text mt="3" color="red.600" fontSize="sm">{error}</Text> : null}
    <Flex justify="end" gap="3" mt="6">
      <Button variant="outline" disabled={saving} onClick={onClose}><X size={17} />Cancelar</Button>
      <Button colorPalette={modeColor} disabled={saving || Boolean(inputError)} onClick={() => void save()}><Check size={17} />{saving ? "Guardando..." : "Guardar"}</Button>
    </Flex>
  </Modal>;
}
function AdditionEmpty({ message, cols = 3 }: { message: string; cols?: number }) { return <Table.Row><Table.Cell colSpan={cols}><Text py="10" textAlign="center" color="gray.500">{message}</Text></Table.Cell></Table.Row>; }

function sessionLabel(s: CashSession): string {
  return `Caja #${s.sessionNumber} — ${formatDate(s.openedAt)}${s.userName ? ` (${s.userName})` : ""}`;
}

function sessionToDateRange(s: CashSession): { dateFrom: string; dateTo: string } {
  const dateFrom = new Date(s.openedAt).toLocaleDateString("en-CA", { timeZone: "America/Bogota" });
  const dateTo = s.closedAt ? new Date(s.closedAt).toLocaleDateString("en-CA", { timeZone: "America/Bogota" }) : "";
  return { dateFrom, dateTo };
}

function StockHistoryTab({ enabled }: { enabled: boolean }) {
  const [logs, setLogs] = useState<StockLog[]>([]); const [types, setTypes] = useState<string[]>([]); const [users, setUsers] = useState<string[]>([]); const [sessions, setSessions] = useState<CashSession[]>([]); const [loading, setLoading] = useState(false); const [search, setSearch] = useState(""); const [page, setPage] = useState(1); const [pageSize, setPageSize] = useState(10); const [filtersOpen, setFiltersOpen] = useState(false); const [summaryOpen, setSummaryOpen] = useState(false); const [sessionId, setSessionId] = useState(""); const [dateFrom, setDateFrom] = useState(""); const [dateTo, setDateTo] = useState(""); const [itemType, setItemType] = useState("ALL"); const [userName, setUserName] = useState(""); const [origin, setOrigin] = useState("ALL"); const [deltaFilter, setDeltaFilter] = useState("ALL"); const [reasonFilter, setReasonFilter] = useState("ALL");
  const requestId = useRef(0);
  const filtered = useMemo(() => { const query = normalize(search.trim()); return logs.filter((log) => (reasonFilter === "skip" ? log.reason === "SKIP" : reasonFilter === "normal" ? log.reason !== "SKIP" : true) && (!query || normalize(log.itemName).includes(query) || normalize(log.userName ?? "").includes(query) || normalize(inventoryTypeLabel(log.itemType)).includes(query))); }, [logs, search, reasonFilter]); const pageItems = pageSize ? filtered.slice((page - 1) * pageSize, page * pageSize) : filtered; const summaryRows = useMemo(() => inventoryService.summarize(logs), [logs]);
  useEffect(() => { if (!enabled) return; void cashRegisterService.listSessions().then(setSessions).catch(() => {}); void load({}); }, [enabled]);
  async function load(filters: { dateFrom?: string; dateTo?: string; itemType?: string; userName?: string; origin?: string; deltaFilter?: string }) { const currentRequest = ++requestId.current; setLoading(true); try { const [items, itemTypes, userNames] = await Promise.all([inventoryService.listStockLogs(filters), inventoryService.distinctItemTypes(), inventoryService.distinctUserNames()]); if (currentRequest !== requestId.current) return; setLogs(items); setTypes(itemTypes); setUsers(userNames); setPage(1); } finally { if (currentRequest === requestId.current) setLoading(false); } }
  async function applyFilters(filters: { sessionId: string; dateFrom: string; dateTo: string; itemType: string; userName: string; origin: string; deltaFilter: string; reasonFilter: string }) { await load({ dateFrom: filters.dateFrom || undefined, dateTo: filters.dateTo || undefined, itemType: filters.itemType === "ALL" ? undefined : filters.itemType, userName: filters.userName || undefined, origin: filters.origin === "ALL" ? undefined : filters.origin, deltaFilter: filters.deltaFilter === "ALL" ? undefined : filters.deltaFilter }); setSessionId(filters.sessionId); setDateFrom(filters.dateFrom); setDateTo(filters.dateTo); setItemType(filters.itemType); setUserName(filters.userName); setOrigin(filters.origin); setDeltaFilter(filters.deltaFilter); setReasonFilter(filters.reasonFilter); setFiltersOpen(false); }
  async function clearFilters() { await load({}); setSessionId(""); setDateFrom(""); setDateTo(""); setItemType("ALL"); setUserName(""); setOrigin("ALL"); setDeltaFilter("ALL"); setReasonFilter("ALL"); setSearch(""); }
  const activeSession = sessions.find((s) => s.id === sessionId) ?? null;
  const filterLabels = [activeSession ? `Caja: ${sessionLabel(activeSession)}` : null, !activeSession && dateFrom ? `Desde: ${formatDay(dateFrom)}` : null, !activeSession && dateTo ? `Hasta: ${formatDay(dateTo)}` : null, itemType !== "ALL" ? `Tipo: ${inventoryTypeLabel(itemType)}` : null, userName ? `Persona: ${userName}` : null, origin !== "ALL" ? `Origen: ${origin === "venta" ? "Venta" : "Manual"}` : null, deltaFilter !== "ALL" ? `Cambio: ${deltaFilter === "positive" ? "Positivo" : "Negativo"}` : null, reasonFilter !== "ALL" ? `Razon: ${reasonFilter === "skip" ? "Solo skips" : "Sin skips"}` : null].filter((label): label is string => Boolean(label));
  if (!enabled) return <Flex h="260px" align="center" justify="center"><Text color="gray.500">El historial se cargara al abrir este tab.</Text></Flex>;
  return <Box w="full" maxW="1280px" mx="auto"><Flex gap="3" wrap="wrap" mb="5"><SearchInput flex="1" minW={{ base: "full", md: "280px" }} placeholder="Buscar por nombre, insumo, factura, usuario..." value={search} onChange={(v) => { setSearch(v); setPage(1); }} /><Button variant="outline" onClick={() => setFiltersOpen(true)}><Filter size={18} />Filtros{filterLabels.length ? ` (${filterLabels.length})` : ""}</Button>{dateFrom && logs.length ? <Button colorPalette="purple" variant="outline" onClick={() => setSummaryOpen(true)}>Resumen</Button> : null}</Flex>{filterLabels.length ? <Flex mb="4" px="3" py="2" bg="purple.50" borderWidth="1px" borderColor="purple.100" borderRadius="md" align="center" justify="space-between" gap="3" wrap="wrap"><Text color="purple.800" fontSize="sm">Filtros activos: {filterLabels.join(" · ")}</Text><Button size="sm" variant="ghost" colorPalette="purple" onClick={() => void clearFilters()}>Limpiar filtros</Button></Flex> : null}<Box bg="white" borderWidth="1px" borderColor="gray.200" borderRadius="md" overflow="hidden"><Box overflowX="auto"><Table.Root size="sm" minW="860px"><Table.Header><Table.Row><Table.ColumnHeader w="160px">Fecha</Table.ColumnHeader><Table.ColumnHeader w="100px">Tipo</Table.ColumnHeader><Table.ColumnHeader>Item</Table.ColumnHeader><Table.ColumnHeader w="90px">Cambio</Table.ColumnHeader><Table.ColumnHeader w="90px">Antes</Table.ColumnHeader><Table.ColumnHeader w="90px">Despues</Table.ColumnHeader><Table.ColumnHeader w="80px">Razon</Table.ColumnHeader></Table.Row></Table.Header><Table.Body>{pageItems.map((log) => <Table.Row key={log.id} bg={log.reason === "SKIP" ? "orange.50" : undefined}><Table.Cell whiteSpace="nowrap">{formatDate(log.createdAt)}</Table.Cell><Table.Cell><Badge colorPalette="purple">{inventoryTypeLabel(log.itemType)}</Badge></Table.Cell><Table.Cell>{log.itemType === "SUPPLY" ? `Insumo - ${log.itemName}` : log.itemName}</Table.Cell><Table.Cell color={log.delta >= 0 ? "green.600" : "red.600"} fontWeight="semibold">{formatDelta(log.delta)}</Table.Cell><Table.Cell>{formatStock(log.stockBefore)}</Table.Cell><Table.Cell>{formatStock(log.stockAfter)}</Table.Cell><Table.Cell>{log.reason === "SKIP" ? <Badge colorPalette="orange" size="sm">Skip</Badge> : null}</Table.Cell></Table.Row>)}{loading ? <HistoryEmpty message="Cargando historial..." /> : null}{!loading && !pageItems.length ? <HistoryEmpty message="No hay movimientos para los filtros seleccionados." /> : null}</Table.Body></Table.Root></Box><PaginationControls total={filtered.length} page={page} pageSize={pageSize} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1); }} /></Box>{filtersOpen ? <HistoryFiltersDialog types={types} users={users} sessions={sessions} initial={{ sessionId, dateFrom, dateTo, itemType, userName, origin, deltaFilter, reasonFilter }} onClose={() => setFiltersOpen(false)} onApply={(filters) => void applyFilters(filters)} /> : null}{summaryOpen ? <StockSummaryDialog rows={summaryRows} dateFrom={dateFrom} dateTo={dateTo || dateFrom} onClose={() => setSummaryOpen(false)} /> : null}</Box>;
}

function HistoryFiltersDialog({ types, users, sessions, initial, onClose, onApply }: { types: string[]; users: string[]; sessions: CashSession[]; initial: { sessionId: string; dateFrom: string; dateTo: string; itemType: string; userName: string; origin: string; deltaFilter: string; reasonFilter: string }; onClose: () => void; onApply: (filters: { sessionId: string; dateFrom: string; dateTo: string; itemType: string; userName: string; origin: string; deltaFilter: string; reasonFilter: string }) => void }) {
  const [sessId, setSessId] = useState(initial.sessionId);
  const [from, setFrom] = useState(initial.dateFrom);
  const [to, setTo] = useState(initial.dateTo);
  const [type, setType] = useState(initial.itemType);
  const [user, setUser] = useState(initial.userName);
  const [org, setOrg] = useState(initial.origin);
  const [delta, setDelta] = useState(initial.deltaFilter);
  const [reason, setReason] = useState(initial.reasonFilter);
  const [error, setError] = useState("");

  function handleSessionChange(id: string) {
    setSessId(id);
    if (id) {
      const s = sessions.find((x) => x.id === id);
      if (s) { const range = sessionToDateRange(s); setFrom(range.dateFrom); setTo(range.dateTo); }
    } else {
      setFrom(""); setTo("");
    }
  }

  function handleFromChange(value: string) { setFrom(value); setSessId(""); }
  function handleToChange(value: string) { setTo(value); setSessId(""); }

  function apply() {
    if (to && from && to < from) { setError("La fecha final no puede ser anterior a la inicial."); return; }
    onApply({ sessionId: sessId, dateFrom: from, dateTo: to, itemType: type, userName: user, origin: org, deltaFilter: delta, reasonFilter: reason });
  }

  const sessionOptions = [{ value: "ALL", label: "Todas las cajas" }, ...sessions.map((s) => ({ value: s.id, label: sessionLabel(s) }))];

  return (
    <Flex position="fixed" zIndex="modal" inset="0" bg="blackAlpha.500" align="center" justify="center" p="4">
      <Flex w="full" maxW="500px" maxH="calc(100vh - 32px)" direction="column" bg="white" borderRadius="md" boxShadow="2xl" overflow="hidden">
        <Flex px="6" pt="6" pb="4" align="center" justify="space-between" borderBottomWidth="1px" borderColor="gray.100" flexShrink="0">
          <Box>
            <Heading size="md">Filtros del historial</Heading>
            <Text mt="1" color="gray.500" fontSize="sm">Combina los filtros que necesites.</Text>
          </Box>
          <Button size="sm" variant="ghost" onClick={onClose}><X size={18} /></Button>
        </Flex>
        <Box flex="1" overflowY="auto" px="6" py="5">
          <Grid templateColumns="1fr 1fr" gap="4">
            <Box gridColumn="1 / -1">
              <Field label="Caja">
                <ScrollableSelect placement="bottom" value={sessId || "ALL"} placeholder="Todas las cajas" options={sessionOptions} onValueChange={(v) => handleSessionChange(v === "ALL" ? "" : v)} />
              </Field>
            </Box>
            {users.length > 0 ? <Box gridColumn="span 2"><Field label="Persona"><ScrollableSelect placement="bottom" value={user || "ALL"} placeholder="Todas las personas" options={[{ value: "ALL", label: "Todas las personas" }, ...users.map((u) => ({ value: u, label: u }))]} onValueChange={(v) => setUser(v === "ALL" ? "" : v)} /></Field></Box> : null}
            <Field label="Desde"><Input type="date" value={from} onChange={(event) => handleFromChange(event.target.value)} /></Field>
            <Field label="Hasta (opcional)"><Input type="date" value={to} onChange={(event) => handleToChange(event.target.value)} /></Field>
            {from && !to && <Text gridColumn="1 / -1" fontSize="xs" color="purple.500">Si no se selecciona, se usa la fecha de hoy como limite ({formatDay(todayIso())}).</Text>}
            <Field label="Tipo de movimiento"><ScrollableSelect placement="top" value={type} placeholder="Todos los tipos" options={[{ value: "ALL", label: "Todos los tipos" }, ...types.map((entry) => ({ value: entry, label: inventoryTypeLabel(entry) }))]} onValueChange={setType} /></Field>
            <Field label="Origen"><ScrollableSelect placement="top" value={org} placeholder="Todos" options={[{ value: "ALL", label: "Todos" }, { value: "manual", label: "Manual" }, { value: "venta", label: "Venta" }]} onValueChange={setOrg} /></Field>
            <Field label="Tipo de cambio"><ScrollableSelect placement="top" value={delta} placeholder="Todos" options={[{ value: "ALL", label: "Todos" }, { value: "positive", label: "Positivo" }, { value: "negative", label: "Negativo" }]} onValueChange={setDelta} /></Field>
            <Field label="Razon"><ScrollableSelect placement="top" value={reason} placeholder="Todos" options={[{ value: "ALL", label: "Todos" }, { value: "normal", label: "Sin skips" }, { value: "skip", label: "Solo skips" }]} onValueChange={setReason} /></Field>
          </Grid>
          {error ? <Text mt="3" color="red.600" fontSize="sm">{error}</Text> : null}
        </Box>
        <Box px="6" pt="4" pb="5" borderTopWidth="1px" borderColor="gray.100" flexShrink="0">
          <Flex justify="end" gap="3">
            <Button variant="outline" onClick={onClose}>Cancelar</Button>
            <Button colorPalette="purple" onClick={apply}><Check size={17} />Aplicar</Button>
          </Flex>
        </Box>
      </Flex>
    </Flex>
  );
}

function StockSummaryDialog({ rows, dateFrom, dateTo, onClose }: { rows: InventorySummaryRow[]; dateFrom: string; dateTo: string; onClose: () => void }) {
  const [exporting, setExporting] = useState(false);
  const sections: Array<{ type: InventoryItemType; title: string }> = [{ type: "SUPPLY", title: "Insumos compartidos" }, { type: "PRODUCT", title: "Stock directo" }, { type: "ADDITION", title: "Adiciones" }];
  const summaryHeaders = ["Item", "Stock inicio", "Stock fin", "Entradas", "Ventas", "Ajuste"];
  async function exportExcel() { setExporting(true); try { await excelService.exportWorkbook(`resumen-inventario-${dateFrom}-${dateTo}`, sections.map((section) => ({ name: section.title, headers: summaryHeaders, rows: rows.filter((row) => row.itemType === section.type).map((row) => ({ Item: row.itemName, "Stock inicio": formatStock(row.stockStart), "Stock fin": formatStock(row.stockEnd), Entradas: row.entries, Ventas: row.sales, Ajuste: row.adjustment })) }))); } catch (error) { notify.error("No se pudo exportar el Excel", error instanceof Error ? error.message : "Intenta de nuevo."); } finally { setExporting(false); } }
  return (
    <Flex position="fixed" zIndex="modal" inset="0" bg="blackAlpha.500" align="center" justify="center" p="4">
      <Flex w="full" maxW="940px" maxH="calc(100vh - 32px)" direction="column" bg="white" borderRadius="md" boxShadow="2xl" overflow="hidden">
        <Flex px="6" pt="6" pb="4" align="center" justify="space-between" borderBottomWidth="1px" borderColor="gray.100" flexShrink="0">
          <Heading size="md">Resumen: {formatDay(dateFrom)} al {formatDay(dateTo)}</Heading>
          <Button size="sm" variant="ghost" onClick={onClose}><X size={18} /></Button>
        </Flex>
        <Box flex="1" overflowY="auto" px="6" py="5">
          {sections.map((section) => { const items = rows.filter((row) => row.itemType === section.type); return items.length ? <Box key={section.type} mb="7"><Heading size="sm" mb="3">{section.title}</Heading><Box overflowX="auto"><Table.Root size="sm" minW="700px"><Table.Header><Table.Row><Table.ColumnHeader>Item</Table.ColumnHeader><Table.ColumnHeader>Stock inicio</Table.ColumnHeader><Table.ColumnHeader>Stock fin</Table.ColumnHeader><Table.ColumnHeader>Entradas</Table.ColumnHeader><Table.ColumnHeader>Ventas</Table.ColumnHeader><Table.ColumnHeader>Ajuste</Table.ColumnHeader></Table.Row></Table.Header><Table.Body>{items.map((row) => <Table.Row key={`${row.itemType}:${row.itemId}`}><Table.Cell>{row.itemName}</Table.Cell><Table.Cell>{formatStock(row.stockStart)}</Table.Cell><Table.Cell>{formatStock(row.stockEnd)}</Table.Cell><Table.Cell>{formatStock(row.entries)}</Table.Cell><Table.Cell color="purple.600" fontWeight="bold">{formatStock(row.sales)}</Table.Cell><Table.Cell color={row.adjustment < 0 ? "red.600" : "green.600"} fontWeight="semibold">{formatDelta(row.adjustment)}</Table.Cell></Table.Row>)}</Table.Body></Table.Root></Box></Box> : null; })}
          {!rows.length ? <Text py="8" textAlign="center" color="gray.500">No hay movimientos para resumir.</Text> : null}
        </Box>
        <Flex px="6" pt="4" pb="5" borderTopWidth="1px" borderColor="gray.100" align="center" justify="space-between" gap="3" flexShrink="0">
          <Text color="gray.500" fontSize="xs">Entradas: movimientos positivos manuales. Ventas: consumos asociados a factura. Ajuste: correcciones y restauraciones.</Text>
          <Flex gap="3" flexShrink="0">
            <Button colorPalette="green" variant="outline" onClick={() => void exportExcel()} loading={exporting} disabled={!rows.length}><Download size={17} />Exportar Excel</Button>
            <Button onClick={onClose}>Cerrar</Button>
          </Flex>
        </Flex>
      </Flex>
    </Flex>
  );
}

function Field({ label, children }: { label: string; children: React.ReactNode }) { return <Box><Text mb="2" fontSize="sm" fontWeight="semibold">{label}</Text>{children}</Box>; }
function HistoryEmpty({ message }: { message: string }) { return <Table.Row><Table.Cell colSpan={6}><Text py="10" textAlign="center" color="gray.500">{message}</Text></Table.Cell></Table.Row>; }
function Modal({ children, maxW }: { children: React.ReactNode; maxW: string }) { return <Flex position="fixed" zIndex="modal" inset="0" bg="blackAlpha.500" align="center" justify="center" p="4"><Box w="full" maxW={maxW} maxH="calc(100vh - 32px)" overflowY="auto" bg="white" borderRadius="md" boxShadow="2xl" p={{ base: "5", md: "7" }}>{children}</Box></Flex>; }
function formatStock(value: number | null) { if (value === null) return "-"; return Number.isInteger(value) ? String(value) : value.toFixed(1); }
function formatDelta(value: number) { return `${value > 0 ? "+" : ""}${formatStock(value)}`; }
function formatDate(value: string) { return new Intl.DateTimeFormat("es-CO", { timeZone: "America/Bogota", day: "2-digit", month: "2-digit", year: "numeric", hour: "2-digit", minute: "2-digit", hour12: true }).format(new Date(value)); }
function formatDay(value: string) { const [year, month, day] = value.split("-"); return `${day}/${month}/${year}`; }
function todayIso(): string { return new Date().toLocaleDateString("en-CA", { timeZone: "America/Bogota" }); }
