import { Badge, Box, Button, Checkbox, Flex, Heading, Input, Stack, Table, Text, Textarea } from "@chakra-ui/react";
import { Check, Filter, Pencil, Plus, Power, Search, Trash2, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { notify } from "../../components/ui/AppToaster";
import { PaginationControls } from "../../components/ui/PaginationControls";
import { ScrollableSelect } from "../../components/ui/ScrollableSelect";
import { productService, type DeductMode, type Product, type ProductOption, type ProductSupply, type ProductSupplyOption } from "./ProductService";
import { appCache } from "../../infrastructure/AppCache";

type StockMode = "infinite" | "direct" | "supplies";
type CategoryOption = { id: string; name: string };

export function ProductsTab({ canEdit }: { canEdit: boolean }) {
  const [products, setProducts] = useState<Product[]>([]); const [categories, setCategories] = useState<CategoryOption[]>([]); const [search, setSearch] = useState(""); const [page, setPage] = useState(1); const [pageSize, setPageSize] = useState(10); const [loading, setLoading] = useState(true); const [filtersOpen, setFiltersOpen] = useState(false); const [categoryFilter, setCategoryFilter] = useState("ALL"); const [statusFilter, setStatusFilter] = useState("ALL"); const [stockFilter, setStockFilter] = useState("ALL");
  const [editing, setEditing] = useState<Product | null | undefined>(undefined); const [deleting, setDeleting] = useState<Product | null>(null); const [deactivating, setDeactivating] = useState<Product | null>(null);
  const filtered = useMemo(() => { const query = search.trim().toLowerCase(); return products.filter((product) => (!query || product.name.toLowerCase().includes(query) || product.categoryName?.toLowerCase().includes(query) || product.description?.toLowerCase().includes(query) || product.optionNames?.toLowerCase().includes(query)) && (categoryFilter === "ALL" || product.categoryId === categoryFilter) && (statusFilter === "ALL" || String(product.active) === statusFilter) && (stockFilter === "ALL" || product.stockMode === stockFilter)); }, [products, search, categoryFilter, statusFilter, stockFilter]);
  const activeFilterLabels = useMemo(() => [categoryFilter !== "ALL" ? `Categoria: ${categories.find((category) => category.id === categoryFilter)?.name ?? "Seleccionada"}` : null, statusFilter !== "ALL" ? `Estado: ${statusFilter === "1" ? "Activos" : "Desactivados"}` : null, stockFilter !== "ALL" ? `Stock: ${{ infinite: "Inventario infinito", direct: "Stock directo", supplies: "Insumos compartidos" }[stockFilter] ?? "Seleccionado"}` : null].filter((label): label is string => Boolean(label)), [categories, categoryFilter, statusFilter, stockFilter]);
  const pageItems = pageSize ? filtered.slice((page - 1) * pageSize, page * pageSize) : filtered;
  useEffect(() => { void load(); }, []);
  async function load() { appCache.invalidate("products"); appCache.invalidate("categories"); setLoading(true); try { const [items, categoryItems] = await Promise.all([productService.list(), productService.categories()]); setProducts(items); setCategories(categoryItems); } catch { notify.error("No fue posible cargar los productos."); } finally { setLoading(false); } }
  async function requestDelete(product: Product) { const check = await productService.deletionCheck(product.id); if (!check.canDelete) { setProducts((current) => current.map((item) => item.id === product.id ? { ...item, deletionReason: check.reason } : item)); notify.error(`No puedes eliminar este producto. ${check.reason}.`); return; } setDeleting(product); }
  async function toggle(product: Product) { if (product.active === 1) { setDeactivating(product); return; } try { await productService.setActive(product, true); await load(); notify.success(`Producto activado: ${product.name}`); } catch { notify.error("No fue posible activar el producto."); } }
  async function confirmDeactivate() { if (!deactivating) return; try { await productService.setActive(deactivating, false); setDeactivating(null); await load(); notify.success(`Producto desactivado: ${deactivating.name}`); } catch { notify.error("No fue posible desactivar el producto."); } }
  async function remove() { if (!deleting) return; try { await productService.remove(deleting); setDeleting(null); await load(); notify.success(`Producto eliminado: ${deleting.name}`); } catch { notify.error("No fue posible eliminar el producto."); } }
  return <Box w="full" maxW="1180px" mx="auto"><Flex gap="3" wrap="wrap" mb="5"><Box flex="1" minW={{ base: "full", md: "260px" }} position="relative"><Search size={17} color="#6b7280" style={{ position: "absolute", left: 12, top: 11, zIndex: 1 }} /><Input pl="10" placeholder="Buscar producto, categoria, descripcion..." value={search} onChange={(event) => { setSearch(event.target.value); setPage(1); }} /></Box><Button variant="outline" onClick={() => setFiltersOpen(true)}><Filter size={18} />Filtros</Button>{canEdit ? <Button colorPalette="purple" onClick={() => setEditing(null)}><Plus size={18} />Nuevo producto</Button> : null}</Flex>{activeFilterLabels.length ? <Flex mb="4" px="3" py="2" bg="purple.50" borderWidth="1px" borderColor="purple.100" borderRadius="md" align="center" justify="space-between" gap="3" wrap="wrap"><Text color="purple.800" fontSize="sm">Filtros activos: {activeFilterLabels.join(" · ")}</Text><Button size="sm" variant="ghost" colorPalette="purple" onClick={() => { setCategoryFilter("ALL"); setStatusFilter("ALL"); setStockFilter("ALL"); setPage(1); }}>Limpiar filtros</Button></Flex> : null}
    <Box bg="white" borderWidth="1px" borderColor="gray.200" borderRadius="md" overflow="hidden"><Box overflowX="auto"><Table.Root size="sm" minW="880px"><Table.Header><Table.Row><Table.ColumnHeader>Nombre</Table.ColumnHeader><Table.ColumnHeader w="190px">Categoria</Table.ColumnHeader><Table.ColumnHeader w="150px">Precio</Table.ColumnHeader>{canEdit ? <Table.ColumnHeader w="340px" textAlign="right">Acciones</Table.ColumnHeader> : null}</Table.Row></Table.Header><Table.Body>{pageItems.map((product) => <Table.Row key={product.id}><Table.Cell><Text fontWeight="semibold">{product.name}</Text>{product.active !== 1 ? <Text fontSize="xs" color="gray.500">Desactivado</Text> : null}</Table.Cell><Table.Cell>{product.categoryName ?? <Text color="gray.400">Sin categoria</Text>}</Table.Cell><Table.Cell><Text fontWeight="semibold">${formatPrice(product.price)}</Text></Table.Cell>{canEdit ? <Table.Cell textAlign="right"><Flex justify="end" align="center" gap="2"><Button size="sm" variant="outline" onClick={() => setEditing(product)}><Pencil size={16} />Editar</Button><Button size="sm" colorPalette={product.active === 1 ? "red" : "gray"} variant={product.active === 1 ? "outline" : "solid"} onClick={() => void toggle(product)}><Power size={16} />{product.active === 1 ? "Desactivar" : "Activar"}</Button><Button size="sm" variant="outline" colorPalette="red" onClick={() => void requestDelete(product)}><Trash2 size={16} />Eliminar</Button></Flex></Table.Cell> : null}</Table.Row>)}{loading ? <EmptyRow columns={canEdit ? 4 : 3} message="Cargando productos..." /> : null}{!loading && !pageItems.length ? <EmptyRow columns={canEdit ? 4 : 3} message="No hay productos para mostrar." /> : null}</Table.Body></Table.Root></Box><PaginationControls total={filtered.length} page={page} pageSize={pageSize} onPageChange={setPage} onPageSizeChange={(size) => { setPageSize(size); setPage(1); }} /></Box>
    {filtersOpen ? <ProductFiltersDialog categories={categories} category={categoryFilter} status={statusFilter} stockMode={stockFilter} onClose={() => setFiltersOpen(false)} onApply={(filters) => { setCategoryFilter(filters.category); setStatusFilter(filters.status); setStockFilter(filters.stockMode); setPage(1); setFiltersOpen(false); }} /> : null}
    {editing !== undefined ? <ProductDialog product={editing} onClose={() => setEditing(undefined)} onSaved={async (product) => { setEditing(undefined); await load(); notify.success(`${editing ? "Producto guardado" : "Producto creado"}: ${product.name}`); }} /> : null}
    {deleting ? <ConfirmDialog title="Eliminar producto" message={`Eliminar producto '${deleting.name}'? Esta accion no se puede deshacer.`} confirmLabel="Eliminar" danger onCancel={() => setDeleting(null)} onConfirm={() => void remove()} /> : null}
    {deactivating ? <ConfirmDialog title="Desactivar producto" message={`Desactivar producto '${deactivating.name}'? No aparecera en el punto de venta ni en Mesas.`} confirmLabel="Desactivar" danger onCancel={() => setDeactivating(null)} onConfirm={() => void confirmDeactivate()} /> : null}
  </Box>;
}

function ProductFiltersDialog({ categories, category, status, stockMode, onClose, onApply }: { categories: CategoryOption[]; category: string; status: string; stockMode: string; onClose: () => void; onApply: (filters: { category: string; status: string; stockMode: string }) => void }) {
  const [draftCategory, setDraftCategory] = useState(category); const [draftStatus, setDraftStatus] = useState(status); const [draftStockMode, setDraftStockMode] = useState(stockMode);
  function clear() { setDraftCategory("ALL"); setDraftStatus("ALL"); setDraftStockMode("ALL"); }
  return (
    <Flex position="fixed" zIndex="modal" inset="0" bg="blackAlpha.500" align="center" justify="center" p="4">
      <Flex w="full" maxW="500px" maxH="calc(100vh - 32px)" direction="column" bg="white" borderRadius="md" boxShadow="2xl" overflow="hidden">
        <Flex px="6" pt="6" pb="4" align="center" justify="space-between" borderBottomWidth="1px" borderColor="gray.100" flexShrink="0">
          <Box>
            <Heading size="md">Filtros de productos</Heading>
            <Text mt="1" color="gray.500" fontSize="sm">Refina el listado por categoria, estado o control de inventario.</Text>
          </Box>
          <Button size="sm" variant="ghost" onClick={onClose}><X size={18} /></Button>
        </Flex>
        <Box flex="1" overflowY="auto" px="6" py="5">
          <Stack gap="5">
            <Field label="Categoria"><ScrollableSelect placement="bottom" value={draftCategory} placeholder="Todas las categorias" options={[{ value: "ALL", label: "Todas las categorias" }, ...categories.map((item) => ({ value: item.id, label: item.name }))]} onValueChange={setDraftCategory} /></Field>
            <Field label="Estado"><ScrollableSelect placement="bottom" value={draftStatus} placeholder="Todos los estados" options={[{ value: "ALL", label: "Todos los estados" }, { value: "1", label: "Activos" }, { value: "0", label: "Desactivados" }]} onValueChange={setDraftStatus} /></Field>
            <Field label="Control de stock"><ScrollableSelect placement="top" value={draftStockMode} placeholder="Todos los controles" options={[{ value: "ALL", label: "Todos los controles" }, { value: "infinite", label: "Inventario infinito" }, { value: "direct", label: "Stock directo" }, { value: "supplies", label: "Insumos compartidos" }]} onValueChange={setDraftStockMode} /></Field>
          </Stack>
        </Box>
        <Box px="6" pt="4" pb="5" borderTopWidth="1px" borderColor="gray.100" flexShrink="0">
          <Flex justify="space-between" gap="3">
            <Button variant="ghost" onClick={clear}>Limpiar filtros</Button>
            <Flex gap="3">
              <Button variant="outline" onClick={onClose}>Cancelar</Button>
              <Button colorPalette="purple" onClick={() => onApply({ category: draftCategory, status: draftStatus, stockMode: draftStockMode })}><Check size={17} />Aplicar</Button>
            </Flex>
          </Flex>
        </Box>
      </Flex>
    </Flex>
  );
}

function ProductDialog({ product, onClose, onSaved }: { product: Product | null; onClose: () => void; onSaved: (product: Product) => Promise<void> }) {
  const [name, setName] = useState(product?.name ?? ""); const [price, setPrice] = useState(product ? String(product.price) : ""); const [categoryId, setCategoryId] = useState(product?.categoryId ?? ""); const [description, setDescription] = useState(product?.description ?? ""); const [stockMode, setStockMode] = useState<StockMode>(product?.stock !== null && product ? "direct" : "infinite"); const [stock, setStock] = useState(product?.stock === null || !product ? "" : String(product.stock));
  const [categories, setCategories] = useState<CategoryOption[]>([]); const [supplies, setSupplies] = useState<ProductSupplyOption[]>([]); const [links, setLinks] = useState<ProductSupply[]>([]); const [options, setOptions] = useState<ProductOption[]>([]); const [optionName, setOptionName] = useState(""); const [editingOption, setEditingOption] = useState<string | null>(null); const [optionDraft, setOptionDraft] = useState(""); const [saving, setSaving] = useState(false); const [error, setError] = useState("");
  useEffect(() => { void (async () => { const [categoryRows, supplyRows, optionRows, linkRows] = await Promise.all([productService.categories(), productService.supplies(), product ? productService.options(product.id) : Promise.resolve([]), product ? productService.productSupplies(product.id) : Promise.resolve([])]); setCategories(categoryRows); setSupplies(supplyRows); setOptions(optionRows); setLinks(linkRows); if (linkRows.length) setStockMode("supplies"); })(); }, [product]);
  function addOption() { const normalized = optionName.trim(); if (!normalized) return; setOptions((current) => [...current, { id: crypto.randomUUID(), name: normalized, active: 1, sortOrder: current.length }]); setOptionName(""); }
  function saveOptionName(option: ProductOption) { const normalized = optionDraft.trim(); if (!normalized) return; setOptions((current) => current.map((item) => item.id === option.id ? { ...item, name: normalized } : item)); setEditingOption(null); setOptionDraft(""); }
  async function save() { const parsedPrice = Number(price.replace(/[.,]/g, "")); const parsedStock = Number(stock); if (!name.trim() || !Number.isFinite(parsedPrice) || parsedPrice < 0) { setError("Completa un nombre y un precio valido."); return; } if (!categoryId) { setError("Selecciona una categoria para el producto."); return; } if (stockMode === "direct" && (!Number.isFinite(parsedStock) || parsedStock < 0)) { setError("Ingresa un stock directo valido."); return; } if (stockMode === "supplies" && links.some((link) => !Number.isFinite(link.quantityPerSale) || link.quantityPerSale <= 0)) { setError("Cada insumo debe tener una cantidad mayor a cero."); return; }
    setSaving(true); setError(""); try { const saved = await productService.save(product, { name, price: parsedPrice, categoryId: categoryId || null, description, stock: stockMode === "direct" ? parsedStock : null }); await productService.setSupplies(saved.id, stockMode === "supplies" ? links : []); await productService.saveOptions(saved.id, options.filter((option) => option.name.trim())); await onSaved(saved); } catch (reason) { setError(reason instanceof Error ? reason.message : "No fue posible guardar el producto."); setSaving(false); } }
  return <Modal maxW="780px"><Heading size="md">{product ? "Editar producto" : "Nuevo producto"}</Heading><Box maxH="calc(100vh - 170px)" overflowY="auto" pr="2"><Flex mt="5" gap="4" direction={{ base: "column", md: "row" }}><Field label="Nombre *"><Input autoFocus value={name} onChange={(event) => setName(event.target.value)} /></Field><Field label="Precio *"><Input inputMode="decimal" placeholder="0" value={price} onChange={(event) => setPrice(event.target.value)} /></Field></Flex><Flex gap="4" direction={{ base: "column", md: "row" }}><Field label="Categoria *"><ScrollableSelect placement="bottom" value={categoryId} placeholder="Selecciona una categoria" options={categories.map((category) => ({ value: category.id, label: category.name }))} onValueChange={setCategoryId} /></Field><Field label="Descripcion"><Textarea resize="vertical" minH="40px" value={description} onChange={(event) => setDescription(event.target.value)} /></Field></Flex><Box mt="6" pt="5" borderTopWidth="1px" borderColor="gray.200"><Heading size="sm">Control de stock</Heading><Flex mt="3" gap="2" wrap="wrap"><ModeButton active={stockMode === "infinite"} onClick={() => setStockMode("infinite")}>Inventario infinito</ModeButton><ModeButton active={stockMode === "direct"} onClick={() => setStockMode("direct")}>Stock directo</ModeButton><ModeButton active={stockMode === "supplies"} onClick={() => setStockMode("supplies")}>Insumos compartidos</ModeButton></Flex>{stockMode === "infinite" ? <Text mt="3" color="gray.500" fontSize="sm">El producto no tendra limite de inventario.</Text> : null}{stockMode === "direct" ? <Field label="Unidades disponibles"><Input w={{ base: "full", md: "220px" }} inputMode="decimal" value={stock} onChange={(event) => setStock(event.target.value)} /></Field> : null}{stockMode === "supplies" ? <SupplyLinks supplies={supplies} links={links} onLinksChange={setLinks} /> : null}</Box><Box mt="6" pt="5" borderTopWidth="1px" borderColor="gray.200"><Heading size="sm">Opciones del producto</Heading><Text mt="1" color="gray.500" fontSize="sm">Sabores, tamanos u otras opciones que el cliente podra elegir.</Text><Flex mt="3" gap="2"><Input placeholder="Ej: Grande, Lychee" value={optionName} onChange={(event) => setOptionName(event.target.value)} onKeyDown={(event) => { if (event.key === "Enter") { event.preventDefault(); addOption(); } }} /><Button variant="outline" onClick={addOption}><Plus size={16} />Agregar</Button></Flex><Stack mt="3" gap="2">{options.map((option) => <Flex key={option.id} align="center" gap="2" justify="space-between" bg="gray.50" p="2" borderRadius="sm">{editingOption === option.id ? <Input size="sm" autoFocus value={optionDraft} onChange={(event) => setOptionDraft(event.target.value)} onKeyDown={(event) => { if (event.key === "Enter") saveOptionName(option); if (event.key === "Escape") setEditingOption(null); }} /> : <Text fontSize="sm" flex="1">{option.name}</Text>}<Flex gap="1"><Button size="xs" variant="ghost" onClick={() => editingOption === option.id ? saveOptionName(option) : (setEditingOption(option.id), setOptionDraft(option.name))}>{editingOption === option.id ? <Check size={14} /> : <Pencil size={14} />}</Button><Button size="xs" variant="ghost" colorPalette="red" onClick={() => setOptions((current) => current.filter((item) => item.id !== option.id))}><X size={14} /></Button></Flex></Flex>)}{!options.length ? <Text mt="3" fontSize="sm" color="gray.500">Sin opciones configuradas.</Text> : null}</Stack></Box></Box>{error ? <Text mt="3" color="red.600" fontSize="sm">{error}</Text> : null}<Flex justify="end" gap="3" mt="6"><Button variant="outline" onClick={onClose} disabled={saving}><X size={17} />Cancelar</Button><Button colorPalette="purple" disabled={saving} onClick={() => void save()}><Check size={17} />{saving ? "Guardando..." : "Guardar"}</Button></Flex></Modal>;
}

function SupplyLinks({ supplies, links, onLinksChange }: { supplies: ProductSupplyOption[]; links: ProductSupply[]; onLinksChange: (links: ProductSupply[]) => void }) {
  const [search, setSearch] = useState("");
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const linkedIds = useMemo(() => new Set(links.map((l) => l.supplyId)), []);
  const [sortedSupplies] = useState(() => {
    if (!linkedIds.size) return supplies;
    return [...supplies.filter((s) => linkedIds.has(s.id)), ...supplies.filter((s) => !linkedIds.has(s.id))];
  });
  const query = search.trim().toLowerCase();
  const visibleSupplies = sortedSupplies.filter((supply) => !query || supply.name.toLowerCase().includes(query));
  function toggle(supply: ProductSupplyOption, checked: boolean) {
    if (checked) {
      onLinksChange([...links.filter((link) => link.supplyId !== supply.id), { supplyId: supply.id, quantityPerSale: 1, deductMode: supply.deductMode }]);
      setDrafts((prev) => ({ ...prev, [supply.id]: "1" }));
    } else {
      onLinksChange(links.filter((link) => link.supplyId !== supply.id));
      setDrafts((prev) => { const next = { ...prev }; delete next[supply.id]; return next; });
    }
  }
  function handleQuantityChange(supplyId: string, value: string) {
    setDrafts((prev) => ({ ...prev, [supplyId]: value }));
    const quantity = Number(value);
    if (Number.isFinite(quantity) && quantity > 0) {
      onLinksChange(links.map((link) => link.supplyId === supplyId ? { ...link, quantityPerSale: quantity } : link));
    }
  }
  function handleDeductModeChange(supplyId: string, mode: DeductMode) {
    onLinksChange(links.map((link) => link.supplyId === supplyId ? { ...link, deductMode: mode } : link));
  }
  function getInputValue(supplyId: string, link: ProductSupply | undefined): string {
    if (supplyId in drafts) return drafts[supplyId];
    if (!link) return "1";
    return link.quantityPerSale > 0 ? String(link.quantityPerSale) : "";
  }
  return <Box mt="4">
    <Text fontSize="sm" color="gray.600">Marca los insumos que consume este producto y ajusta la cantidad por venta.</Text>
    <Text fontSize="xs" color="gray.500" mt="1"><Text as="span" fontWeight="semibold" color="purple.700">Siempre</Text> descuenta automaticamente al vender. <Text as="span" fontWeight="semibold" color="orange.600">Preguntar</Text> le muestra al cajero un modal para confirmar o saltarse el descuento en cada venta.</Text>
    <Box mt="3" position="relative" maxW="380px"><Search size={16} color="#6b7280" style={{ position: "absolute", left: 11, top: 10, zIndex: 1 }} /><Input pl="9" size="sm" placeholder="Buscar insumo..." value={search} onChange={(event) => setSearch(event.target.value)} /></Box>
    <Stack mt="3" maxH="180px" overflowY="auto" borderWidth="1px" borderColor="gray.200" borderRadius="md" p="2" gap="1">
      {visibleSupplies.map((supply) => {
        const link = links.find((entry) => entry.supplyId === supply.id);
        const checked = Boolean(link);
        const inputVal = getInputValue(supply.id, link);
        const valid = !checked || (Number(inputVal) > 0);
        return <Flex key={supply.id} align="center" gap="2" p="2" borderRadius="sm" bg={checked ? "purple.50" : "transparent"} wrap="wrap">
          <Checkbox.Root checked={checked} onCheckedChange={(details) => toggle(supply, details.checked === true)} flex="1" minW="120px">
            <Checkbox.HiddenInput /><Checkbox.Control /><Checkbox.Label>{supply.name}</Checkbox.Label>
          </Checkbox.Root>
          <Text fontSize="xs" color="gray.500">Cant.</Text>
          <Input w="72px" size="sm" inputMode="decimal" disabled={!checked} value={checked ? inputVal : "1"} borderColor={valid ? undefined : "red.500"} onChange={(event) => handleQuantityChange(supply.id, event.target.value)} />
          {checked && (
            <Flex gap="1">
              <Button size="xs" variant={link?.deductMode === "always" ? "solid" : "outline"} colorPalette={link?.deductMode === "always" ? "purple" : "gray"} onClick={() => handleDeductModeChange(supply.id, "always")}>Siempre</Button>
              <Button size="xs" variant={link?.deductMode === "ask" ? "solid" : "outline"} colorPalette={link?.deductMode === "ask" ? "orange" : "gray"} onClick={() => handleDeductModeChange(supply.id, "ask")}>Preguntar</Button>
            </Flex>
          )}
        </Flex>;
      })}
      {!visibleSupplies.length ? <Text py="5" textAlign="center" color="gray.500" fontSize="sm">No hay insumos disponibles.</Text> : null}
    </Stack>
  </Box>;
}
function ModeButton({ active, onClick, children }: { active: boolean; onClick: () => void; children: React.ReactNode }) { return <Button size="sm" variant={active ? "solid" : "outline"} colorPalette={active ? "purple" : "gray"} onClick={onClick}>{children}</Button>; }
function Field({ label, children }: { label: string; children: React.ReactNode }) { return <Box mt="4" flex="1"><Text mb="2" fontSize="sm" fontWeight="semibold">{label}</Text>{children}</Box>; }
function ConfirmDialog({ title, message, confirmLabel, danger, onCancel, onConfirm }: { title: string; message: string; confirmLabel: string; danger?: boolean; onCancel: () => void; onConfirm: () => void }) { return <Modal maxW="460px"><Heading size="md">{title}</Heading><Text mt="3" color="gray.600">{message}</Text><Flex justify="end" gap="3" mt="6"><Button variant="outline" onClick={onCancel}>Cancelar</Button><Button colorPalette={danger ? "red" : "purple"} onClick={onConfirm}>{confirmLabel}</Button></Flex></Modal>; }
function EmptyRow({ columns, message }: { columns: number; message: string }) { return <Table.Row><Table.Cell colSpan={columns}><Text py="10" textAlign="center" color="gray.500">{message}</Text></Table.Cell></Table.Row>; }
function Modal({ children, maxW }: { children: React.ReactNode; maxW: string }) { return <Flex position="fixed" zIndex="modal" inset="0" bg="blackAlpha.500" align="center" justify="center" p="4"><Box w="full" maxW={maxW} bg="white" borderRadius="md" boxShadow="2xl" p={{ base: "5", md: "7" }}>{children}</Box></Flex>; }
function formatPrice(value: number) { return new Intl.NumberFormat("es-CO", { minimumFractionDigits: Number.isInteger(value) ? 0 : 2, maximumFractionDigits: 2 }).format(value); }
function formatQuantity(value: number) { return Number.isInteger(value) ? String(value) : value.toFixed(2); }
