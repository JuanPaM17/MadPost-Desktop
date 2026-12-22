# Lote 0.1 - Auditoria Tecnica Profunda: Interfaz Web Local MadPost

---

## Seccion 1 - Inventario Completo del HTTP API

### 1.1 Tabla de Endpoints

| Metodo | Ruta | Modulo | Acceso | Auth | Notas |
|--------|------|--------|--------|------|-------|
| GET | `/api/v1/auth/ping` | auth | publico | - | devuelve version |
| POST | `/api/v1/auth/login` | auth | publico | - | bcrypt verify, genera JWT |
| GET | `/api/v1/auth/device-status` | auth | publico | - | query param `deviceId` |
| GET | `/api/v1/auth/profile` | auth | JWT | cualquier rol | lee users DB |
| PATCH | `/api/v1/auth/profile` | auth | JWT | cualquier rol | cambia username/display/password |
| GET | `/api/v1/devices` | auth | JWT | ADMIN/SUPERADMIN | lista mobile_devices |
| PATCH | `/api/v1/devices/{id}` | auth | JWT | ADMIN/SUPERADMIN | alias o status |
| DELETE | `/api/v1/devices/{id}` | auth | JWT | ADMIN/SUPERADMIN | elimina dispositivo |
| GET | `/api/v1/catalog/categories` | catalog | JWT | cualquier rol | hidden=0 |
| GET | `/api/v1/catalog/products` | catalog | JWT | cualquier rol | incluye options, supplies, stock_mode |
| GET | `/api/v1/catalog/additions` | catalog | JWT | cualquier rol | active=1 |
| GET | `/api/v1/catalog/combos` | catalog | JWT | cualquier rol | incluye items con flags |
| GET | `/api/v1/catalog/sauces` | catalog | JWT | cualquier rol | active=1 |
| GET | `/api/v1/sales` | sales | JWT | cualquier rol | SELLER forzado a "attended" |
| POST | `/api/v1/sales` | sales | JWT | cualquier rol | crea venta completa |
| GET | `/api/v1/sales/{id}` | sales | JWT | cualquier rol | detalle con items y stock_logs |
| GET | `/api/v1/tables` | tables | JWT | cualquier rol | lista tablas con estado |
| GET | `/api/v1/tables/floor-plan` | tables | JWT | cualquier rol | plano con paredes/decorativos |
| GET | `/api/v1/tables/{id}` | tables | JWT | cualquier rol | una mesa con estado |
| GET | `/api/v1/tables/{id}/order` | tables | JWT | cualquier rol | orden abierta o null |
| POST | `/api/v1/tables/{id}/order` | tables | JWT | cualquier rol | abre orden nueva |
| POST | `/api/v1/tables/{id}/order/clients` | tables | JWT | cualquier rol | agrega cliente a orden |
| POST | `/api/v1/tables/{id}/order/items` | tables | JWT | cualquier rol | agrega items a cliente |
| DELETE | `/api/v1/tables/{id}/order/items/{item_id}` | tables | JWT | cualquier rol | elimina item |
| PATCH | `/api/v1/tables/{id}/order/items/{item_id}/notes` | tables | JWT | cualquier rol | notas de item |
| PUT | `/api/v1/tables/{id}/order/items/{item_id}/sauces` | tables | JWT | cualquier rol | reemplaza salsas |
| POST | `/api/v1/tables/{id}/order/pay` | tables | JWT | cualquier rol | pago parcial o total |
| POST | `/api/v1/tables/{id}/order/cancel` | tables | JWT | cualquier rol | cancela orden |
| PATCH | `/api/v1/tables/{id}/order/delivery` | tables | JWT | cualquier rol | tipo de domicilio |
| PATCH | `/api/v1/tables/{id}/order/card` | tables | JWT | cualquier rol | flag is_card |
| PATCH | `/api/v1/tables/{id}/order/clients/{client_id}/name` | tables | JWT | cualquier rol | nombre cliente |
| PATCH | `/api/v1/tables/{id}/order/clients/{client_id}/notes` | tables | JWT | cualquier rol | notas cliente |
| DELETE | `/api/v1/tables/{id}/order/clients/{client_id}` | tables | JWT | cualquier rol | cancela cliente |
| POST | `/api/v1/tables/{id}/order/transfer/items` | tables | JWT | cualquier rol | mueve items a otra mesa |
| POST | `/api/v1/tables/{id}/order/transfer/client` | tables | JWT | cualquier rol | mueve cliente a otra mesa |
| POST | `/api/v1/tables/{id}/order/comanda` | tables | JWT | cualquier rol | envia comanda a cocina |
| GET | `/api/v1/tables/{id}/order/comandas` | tables | JWT | cualquier rol | historial de comandas |
| POST | `/api/v1/tables/{id}/order/comandas/{id}/reprint` | tables | JWT | cualquier rol | reimprime comanda (stub) |
| GET | `/api/v1/tables/{id}/order/receipts` | tables | JWT | cualquier rol | ventas de la orden actual |
| POST | `/api/v1/tables/{id}/order/receipts/{id}/print` | tables | JWT | cualquier rol | imprime recibo (stub) |
| GET | `/api/v1/tables/{id}/history` | tables | JWT | cualquier rol | ultimas 20 ordenes cerradas |
| GET | `/api/v1/cash/session/current` | cash | JWT | cualquier rol | sesion de caja activa |
| GET | `/api/v1/dashboard/summary` | dashboard | JWT | cualquier rol | resumen de estado general |
| GET | `/api/v1/config/max-sauces` | config | JWT | cualquier rol | max_sauces de tenant |
| GET | `/api/v1/config/delivery-types` | config | JWT | cualquier rol | tipos de domicilio |

**Total: 46 endpoints.** No existe API para: historial de ventas con filtros avanzados, estadisticas, inventario, productos CRUD, usuarios CRUD, configuracion de tenant, caja (abrir/cerrar/movimientos).

### 1.2 Control de Acceso Real

El auth middleware (`api/mod.rs`) verifica el JWT y puebla `Extension<AuthUser>`. El campo `role` en `AuthUser` contiene el rol del usuario. Sin embargo, **ningun endpoint de ventas, mesas o catalogo verifica permisos finos** (no hay chequeo de `PermissionCode`). La unica verificacion de rol granular esta en `/api/v1/devices` (ADMIN/SUPERADMIN) y en la query de `GET /api/v1/sales` (SELLER vs otros). Un SELLER puede llamar cualquier endpoint de tablas o ventas sin restriccion adicional de permiso.

---

## Seccion 2 - Matriz de Comparacion Desktop vs HTTP

### 2.1 Autenticacion

| Aspecto | Desktop (TypeScript) | HTTP API (Rust) |
|---------|---------------------|-----------------|
| Verificacion contrasena | bcryptjs (TS) | bcrypt crate (Rust) |
| Formato hash | compatible ($2b$) | compatible ($2b$) |
| Secreto JWT | ephemeral, generado en start_api | mismo, compartido via ApiContext |
| Expiracion JWT | - | 30 dias (JWT_EXPIRY_SECS = 60*60*24*30) |
| Permisos finos | PermissionCode[] cargado de DB | NO - solo rol string en claims |
| Session storage | SessionContext singleton (RAM) | JWT stateless |
| Logout invalidacion | sessionContext.logout() | no existe - JWT no revocable |
| deviceId | flujo pending/approved/revoked | mismo flujo en Rust |
| SUPERADMIN | hardcoded en AuthService.ts | no existe concepto especial |

**Brecha critica:** El Desktop carga permisos finos de la tabla `user_permissions` al hacer login. La API HTTP solo incluye `role` en el JWT. Si se quiere controlar que un SELLER web no pueda, por ejemplo, cancelar ordenes, habria que agregar chequeos de permiso en el servidor Rust o incluir permisos en el JWT.

### 2.2 Home / Dashboard

| Aspecto | Desktop (HomeView) | HTTP API |
|---------|--------------------|----------|
| Endpoint equivalente | no, se construye con multiples queries IPC | `GET /api/v1/dashboard/summary` |
| Datos disponibles | caja activa, ventas hoy, productos activos, stock bajo, quick links | caja activa, productos activos, total mesas, mesas con ordenes |
| Ventas hoy | si (admin) | no incluido en summary |
| Stock bajo | si (admin) | no incluido |
| Quick links personalizados | si (tabla user_quick_links) | no existe endpoint |
| Accesos configurables | si | no |

**Brecha:** `GET /api/v1/dashboard/summary` es suficiente para una pantalla home basica. No incluye ventas del dia ni alerta de stock bajo. Quick links no tienen API.

### 2.3 POS

| Aspecto | Desktop (PosView + SaleService) | HTTP API (POST /api/v1/sales) |
|---------|---------------------------------|-------------------------------|
| Catalogo | IPC -> plugin-sql queries | GET /catalog/* completo |
| Crear venta | SaleService.confirm() | POST /api/v1/sales |
| Deduccion de stock | SI - completa (productos + insumos + adiciones) | NO - completamente ausente |
| Sync queue enqueue | SI - sales, sale_items, additions, sauces, stock_logs, supplies, products | NO - no hay sync_queue |
| Audit log | SI - CREAR_VENTA | NO |
| Formato invoice_number | YYYYMMDD-NNNN (ej. 20241225-0001) | YYYY-MM-DD-NNNN (ej. 2024-12-25-0001) |
| Conteo para invoice_number | LIKE 'YYYYMMDD%' | COUNT WHERE created_at >= 'YYYY-MM-DDT00:00:00' |
| Descuentos | discount_type, discount_value en payload | NO - campos no presentes en body ni INSERT |
| Validacion caja abierta | si, via cash_sessions | si, mismo query |
| Generacion PDF | jsPDF + invoke(save_and_open_invoice_pdf) | no existe |
| Impresion recibo | invoke(print_comanda via ESC/POS) | no existe (stub retorna error) |

**Brechas criticas:**
1. Sin deduccion de stock: las ventas web no reduciran inventario.
2. Sin sync_queue: las ventas web nunca llegaran a Supabase.
3. Sin audit log: no hay trazabilidad de quien vendio que desde la web.
4. Colision de invoice_number: formato diferente causa que los contadores diarios sean independientes. Si Desktop ha creado 3 ventas hoy (20241225-0001, 0002, 0003) y la web crea una, el Rust cuenta 3 sales desde T00:00:00 y genera 2024-12-25-0004 correctamente. Pero si la web crea ventas primero y el Desktop luego, el Desktop usa LIKE `20241225%` que NO matchea el formato `2024-12-25-0001`, por lo que el contador Desktop parte desde 0001 de nuevo, **produciendo invoice_numbers duplicados**.

### 2.4 Mesas

| Aspecto | Desktop (TablesView) | HTTP API |
|---------|---------------------|---------|
| Ver plano/lista | invoke + plugin-sql | GET /api/v1/tables + GET /floor-plan |
| Abrir orden | plugin-sql directo | POST /api/v1/tables/{id}/order |
| Agregar cliente | plugin-sql | POST .../clients |
| Agregar items | plugin-sql | POST .../items |
| Combo parent tracking | correcto en Desktop | BUG: parent_map usa item_id -> item_id en lugar de input_id -> db_id |
| Pago | TablesView -> pago completo | POST .../pay |
| Deduccion de stock al pagar | SI | NO - pay_order no deduce stock |
| Sync al pagar | SI | NO |
| Audit al pagar | SI | NO |
| Cancelar orden | plugin-sql + audit | POST .../cancel - escribe audit_log con user_name="" |
| Cancelar cliente | plugin-sql + audit | DELETE .../clients/{id} - escribe audit_log con user_name="" |
| Enviar comanda | invoke(print_comanda) | POST .../comanda - SI inserta en DB, NO imprime fisicamente |
| Reimpresion comanda | invoke(print_comanda) | POST .../comandas/{id}/reprint - stub, retorna `ok: false` |
| Imprimir recibo | invoke(print_comanda) | POST .../receipts/{id}/print - stub, retorna `ok: false` |
| Transferir items/cliente | plugin-sql | POST .../transfer/* - implementado en Rust |

**Brechas en mesas:**
1. `pay_order` no deduce stock, no encola sync, no escribe audit.
2. `cancel_order` y `cancel_client` escriben `user_name: ""` en audit_log.
3. Bug en combo parent_map afecta la vinculacion de items hijos con sus padres.
4. Enviar comanda funciona (inserta en DB) pero NO imprime fisicamente.

### 2.5 Historial

| Aspecto | Desktop (HistoryView) | HTTP API |
|---------|-----------------------|---------|
| Listar ventas | plugin-sql queries con filtros fecha/metodo/usuario | GET /api/v1/sales?filter= |
| Filtros disponibles | fecha inicio/fin, metodo pago, usuario | solo attended/collected/all |
| Detalle venta | panel lateral completo | GET /api/v1/sales/{id} |
| Stock logs | si | si |
| Imprimir | invoke(save_and_open_invoice_pdf) + jsPDF | no existe |
| Editar venta | modal con SaleService.updateSalePaymentAndMeta | no existe endpoint |
| Eliminar venta | SUPERADMIN, restaura stock | no existe endpoint |
| WhatsApp | buildWhatsAppUrl + invoke(open_help_url) | no existe |

La pantalla de historial web seria read-only. Los filtros avanzados (rango de fechas, metodo de pago) requieren trabajo adicional en el endpoint de listado.

### 2.6 Mi Perfil

| Aspecto | Desktop | HTTP API |
|---------|---------|---------|
| Ver perfil | plugin-sql, sessionContext | GET /api/v1/auth/profile |
| Cambiar username | si | si (PATCH /api/v1/auth/profile) |
| Cambiar display_name | si | si |
| Cambiar password | si, verifica actual | si, verifica actual |
| Verificacion de actual | bcryptjs | bcrypt crate |

Perfil web: paridad casi completa. Sin observaciones criticas.

---

## Seccion 3 - Duplicacion de Logica de Negocio

### 3.1 Inventario de Duplicacion

| Logica | TypeScript | Rust | Estado |
|--------|-----------|------|--------|
| Verificar caja abierta | SaleService | sales.rs, tables.rs | Duplicada - coherente |
| next_invoice_number | SaleService.nextInvoiceNumber() | sales.rs::next_invoice_number, tables.rs | Duplicada - **INCOMPATIBLE** (formato distinto) |
| Insertar sale + items + additions + sauces | SaleService.confirm() | sales.rs::create_sale, tables.rs::pay_order | Duplicada - parcialmente |
| Deducir stock productos | SaleService.deductProductStock() | **NO EXISTE** | Solo en TS |
| Deducir stock adiciones | SaleService.deductAdditionStock() | **NO EXISTE** | Solo en TS |
| Encolar sync_queue | SaleService, updateSalePaymentAndMeta | **NO EXISTE** | Solo en TS |
| Escribir audit_log | auditService.log() | tables.rs cancel_order/cancel_client (con user_name vacio) | Parcial, incompleta en Rust |
| Verificar password | AuthService (bcryptjs) | auth.rs (bcrypt) | Duplicada - compatible |
| Generar JWT | - | api/mod.rs::make_jwt | Solo en Rust |
| Decodificar JWT | - | api/mod.rs::verify_jwt | Solo en Rust |
| build_item_json (stock info) | - | tables.rs::build_item_json | Solo en Rust (con query a columna que puede no existir) |
| Calcular cambio | SaleService | sales.rs, tables.rs | Duplicada - coherente |
| UUID generation | uuidv4 (npm) | sales.rs::new_uuid (implementacion propia) | Duplicada - compatible RFC4122 |

### 3.2 La Duplicacion Mas Peligrosa: invoice_number

Archivo `src/features/pos/SaleService.ts`, lineas 88-96:
```typescript
const prefix = format(now, "yyyyMMdd"); // "20241225"
// count WHERE invoice_number LIKE prefix + "%"
// resultado: "20241225-0001"
```

Archivo `src-tauri/src/api/sales.rs`, lineas 138-146:
```rust
let today = &now[..10]; // "2024-12-25"
// count WHERE created_at >= "2024-12-25T00:00:00"
// resultado: "2024-12-25-0001"
```

Los dos formatos son mutuamente invisibles. El query del Desktop (`LIKE '20241225%'`) nunca matchea `2024-12-25-0001`. El query de Rust (count por fecha) si matchea ventas Desktop porque `created_at >= '2024-12-25T00:00:00'` no depende del formato del invoice_number.

**Escenario de colision:**
- Desktop crea ventas: `20241225-0001`, `20241225-0002`
- Web crea venta: cuenta 2 ventas de hoy, genera `2024-12-25-0003` (correcto)
- Desktop crea otra: cuenta 2 ventas (sus propias 2, no ve la web), genera `20241225-0003`
- Ahora existen dos ventas con secuencia "0003" en el mismo dia, formatos distintos pero numeracion colisionada visualmente en reportes.

---

## Seccion 4 - Concurrencia SQLite

### 4.1 Configuracion Actual

**WAL mode:** No se configura en ninguna parte del codigo. Todas las conexiones Rust usan `rusqlite::Connection::open()` sin pragmas adicionales.

**busy_timeout:** No configurado en Rust. No configurado en plugin-sql (TypeScript).

**Conexiones simultaneas posibles:**
- Una conexion larga: `@tauri-apps/plugin-sql` mantiene una conexion persistente para el Desktop.
- Una conexion corta por request HTTP: cada handler Rust abre y cierra su propia conexion via `spawn_blocking`.

### 4.2 Riesgos

Sin WAL, sin busy_timeout: en modo DELETE, SQLite solo permite un escritor a la vez y bloquea lectores mientras escribe. Dos requests HTTP simultaneos que escriban reciben `SQLITE_BUSY` y fallan con error 500.

Con WAL: lectores nunca bloquean escritores. Escritores solo bloquean a otros escritores. `busy_timeout` de 3-5 segundos resuelve la mayoria de colisiones bajo carga normal.

**Evaluacion de riesgo:** Alto en produccion. Un local con 2-3 vendedores web simultaneos + Desktop activo experimentara errores 500 esporadicos en operaciones de escritura sin WAL.

### 4.3 Transacciones

Los handlers Rust NO usan transacciones explicitas. `pay_order` hace multiples inserts sin `BEGIN TRANSACTION`. Si falla en el tercer insert, los primeros quedan persistidos.

---

## Seccion 5 - Mecanismo de Impresion

### 5.1 Arquitectura Actual de Impresion (Desktop)

```
TypeScript (SaleService / TablesView)
  -> invoke("print_comanda", { printer, lines })       [Tauri IPC]
  -> src-tauri/src/lib.rs::print_comanda()
  -> winspool Win32 API (OpenPrinter, StartDocPrinter, WritePrinter)
  -> impresora ESC/POS fisica
```

### 5.2 Situacion en HTTP API

Los handlers `reprint_comanda` y `print_receipt` estan implementados pero retornan explicitamente:
```
{ "ok": false, "printError": "Impresion desde API movil no disponible; use la app de escritorio." }
```

`send_comanda` SI inserta en la tabla `comandas` y `comanda_items`, pero tampoco imprime.

### 5.3 Gap Arquitectonico

`ApiContext` no tiene referencia al `AppHandle` de Tauri ni a los handles de winspool. El servidor HTTP corre en un `tokio::task` sin acceso al estado de la ventana Tauri. Para imprimir desde HTTP se necesita extraer la logica de impresion winspool a una funcion Rust pura que no dependa del `AppHandle`.

---

## Seccion 6 - WebSockets y Sincronizacion en Tiempo Real

### 6.1 Implementacion Actual

- Valida JWT via query param `?token=` al hacer handshake WS.
- Conexiones desde loopback bypassan la validacion de token.
- Rastrea clientes en `Arc<Mutex<HashMap<String, WsClientInfo>>>` keyed por IP.
- Solo envia mensajes del servidor al cliente (broadcast unidireccional).

### 6.2 Eventos Existentes

| Evento | Cuando se emite |
|--------|----------------|
| `TABLE_UPDATED` | invoke("broadcast_table_updated") desde Desktop |
| `SALE_CREATED` | POST /api/v1/sales |
| `TABLE_UPDATED` | pay_order, cancel_order, add_items, delete_item, transfer*, patch_* |

### 6.3 Gap

No existe evento `SALE_CREATED` emitido desde `pay_order` en mesas. Cuando una orden de mesa se paga, se emite `TABLE_UPDATED` pero no `SALE_CREATED`.

---

## Seccion 7 - Ciclo de Vida del Servidor

### 7.1 Inicio

El servidor solo arranca si `tenants.mobile_server_enabled = 1`. Es opt-in.

**JWT secret:** Se genera la primera vez que `start_api()` es llamado. Si el proceso Tauri termina completamente, el secreto se pierde y todos los tokens quedan invalidos en la proxima ejecucion.

### 7.2 Detencion

Cuando el Desktop hace logout, `PostLoginCoordinator.stop()` llama `stop_mobile_api`. Todos los clientes web pierden conectividad sin notificacion previa.

**Brecha arquitectonica:** La decision aprobada es que el servidor permanezca activo mientras MadPost este corriendo aunque el usuario Desktop cierre sesion. Esto requiere desacoplar el ciclo de vida del servidor del ciclo de vida de la sesion Desktop.

---

## Seccion 8 - Seguridad

### 8.1 Autenticacion y Tokens

| Aspecto | Evaluacion |
|---------|-----------|
| Algoritmo JWT | HS256 con secreto de 32 bytes. Adecuado. |
| Generacion del secreto | `rand_byte()` usa `SystemTime` + contador atomico. NO es CSPRNG. Predecible si el atacante conoce el timestamp de inicio. |
| Expiracion | 30 dias. Larga para un token sin revocacion. |
| Revocacion | No existe. Un token robado es valido 30 dias. |
| HTTPS | No configurado. HTTP plano en red local. |

### 8.2 CORS

```rust
CorsLayer::new()
    .allow_origin(Any)
    .allow_methods(Any)
    .allow_headers(Any)
```

CORS completamente abierto.

### 8.3 Autorizacion en Endpoints

La mayoria de endpoints aceptan cualquier rol autenticado. No hay verificacion de permisos finos.

### 8.4 SQL Injection

Todos los queries en Rust usan parametros posicionales con `rusqlite::params![]`. Sin vulnerabilidades de SQL injection detectadas.

### 8.5 Credenciales Hardcodeadas

`src/features/auth/AuthService.ts` contiene credenciales de SUPERADMIN en texto plano en el codigo fuente. Este riesgo preexiste y no es introducido por la interfaz web.

---

## Seccion 9 - Dependencias Nativas del Frontend

### 9.1 Clasificacion

| API / Plugin | Usado en | Reemplazable para web |
|---|---|---|
| `@tauri-apps/api/core` invoke | PosView, TablesView, toda la app | SI - via fetch() al HTTP API |
| `@tauri-apps/plugin-sql` | PosService, TablesService, etc. | SI - via fetch() al HTTP API |
| `@tauri-apps/plugin-fs` readFile | SaleService.generateAndSaveInvoice | NO directamente |
| `jsPDF` | SaleService.generateAndSaveInvoice | SI - jsPDF corre en browser |
| `bcryptjs` | AuthService (login Desktop) | NO necesario en web |
| `@tauri-apps/api/event` listen | Varios componentes | NO - web usa WebSocket |
| `sessionContext` singleton | Toda la app | SI - reemplazar con estado web |
| `invoke("print_comanda")` | SaleService, TablesView | PARCIAL - el servidor puede imprimir con endpoint dedicado |

---

## Seccion 10 - Informe Final Estructurado

### 10.1 Brechas Criticas (Bloquean Produccion)

**BC-01: Invoice number incompatible**
- Ubicacion: `SaleService.ts:88-96` vs `sales.rs:138-146` vs `tables.rs:1016-1023`
- Impacto: Duplicacion de numeros de factura en el mismo dia cuando Desktop y web operan simultaneamente.

**BC-02: Sin deduccion de stock en ventas web**
- Ubicacion: `sales.rs::create_sale`, `tables.rs::pay_order`
- Impacto: Inventario incorrecto despues de ventas web.

**BC-03: Sin sync_queue en ventas web**
- Ubicacion: `sales.rs::create_sale`, `tables.rs::pay_order`
- Impacto: Las ventas creadas desde la web nunca se sincronizan a Supabase.

**BC-04: Sin WAL ni busy_timeout**
- Ubicacion: `mobile_api.rs::start_api`, todos los `open_db()` en handlers
- Impacto: Errores 500 esporadicos bajo carga concurrente minima.

### 10.2 Brechas Importantes

**BI-01: Sin audit_log en operaciones web**
**BI-02: user_name vacio en audit_log de cancelaciones** (`cancel_order`, `cancel_client`)
**BI-03: Impresion fisica no disponible desde web**
**BI-04: Ciclo de vida del servidor acoplado a sesion Desktop**
**BI-05: Enviar comanda (cocina) no imprime**

### 10.3 Brechas Menores

**BM-01: Bug combo parent_map en add_items**
**BM-02: Sin filtros avanzados en GET /api/v1/sales**
**BM-03: Sin endpoint para ventas del dia en dashboard**
**BM-04: JWT no revocable, expiracion 30 dias**
**BM-05: rand_byte() no es CSPRNG**
**BM-06: HTTP sin TLS en red local**
**BM-07: Permisos finos no verificados en HTTP API**

### 10.4 Lo que Funciona Correctamente

- Catalogo completo con informacion de stock_mode.
- Autenticacion JWT con bcrypt, compatible con hashes del Desktop.
- Todas las operaciones de mesas en DB.
- WebSocket broadcast funcional en ambas direcciones.
- GET /api/v1/sales/{id} incluye stock_logs correctamente.
- Perfil de usuario con cambio de password.
- Configuracion (delivery_types, max_sauces).
- mDNS para descubrimiento de red local.
- Control de sesion de caja abierta en creacion de ventas.

### 10.5 Pantallas Web: Viabilidad por Modulo

| Modulo | Viabilidad | Condiciones |
|--------|-----------|-------------|
| Home / Dashboard | Alta | Faltan ventas-hoy y stock-bajo en summary |
| POS | Media | BC-01, BC-02, BC-03 deben resolverse primero |
| Tables | Media | Mismo que POS + BI-01, BI-02, bug BM-01 |
| History (read-only) | Alta | Filtros avanzados ausentes pero operacion basica funciona |
| Profile | Alta | Paridad casi completa |

### 10.6 Orden de Resolucion Recomendado

1. BC-04 WAL + busy_timeout
2. BC-01 Unificar invoice_number
3. BC-02 Deducir stock en Rust
4. BC-03 sync_queue en Rust
5. BI-04 Desacoplar servidor de sesion Desktop
6. BI-01 + BI-02 Audit logs completos
7. BI-03 + BI-05 Impresion desde HTTP
8. BM-01 Bug combo parent_map
