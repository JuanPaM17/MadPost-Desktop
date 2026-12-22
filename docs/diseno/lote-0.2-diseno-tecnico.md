# Lote 0.2 - Diseno Tecnico Definitivo: Modo Web Local MadPost

---

## 1. Arquitectura Tecnica Propuesta

### 1.1 Principio Rector

Un unico proyecto React. Un unico proceso Rust. Una unica base de datos SQLite. Las reglas de negocio que producen efectos en la base de datos (ventas, inventario, caja, mesas, audit, sync) viven exclusivamente en Rust como funciones de dominio reutilizables. Los comandos Tauri y los handlers Axum son adaptadores delgados sobre esas funciones: reciben parametros, llaman la funcion de dominio, retornan el resultado. El frontend React no sabe como se ejecuto la operacion.

### 1.2 Diagrama de Componentes

```
+---------------------------------------------------------------------------+
|  Proceso Tauri (Windows)                                                  |
|                                                                           |
|  +---------------------+    +------------------------------------------+ |
|  |  Frontend React     |    |  Rust Core                               | |
|  |  (Vite / build)     |    |                                          | |
|  |                     |    |  +----------------------------------+    | |
|  |  +---------------+  |    |  |  domain/                        |    | |
|  |  | ServiceProxy  |  |    |  |  - sale_service.rs              |    | |
|  |  | (ITransport)  |  |    |  |  - table_service.rs             |    | |
|  |  +------+--------+  |    |  |  - inventory_service.rs         |    | |
|  |         |           |    |  |  - invoice.rs                   |    | |
|  |  +------v--------+  |    |  |  - audit_service.rs             |    | |
|  |  |TauriTransport |--+----+->|  - sync_service.rs              |    | |
|  |  | invoke()      |  |    |  |  - print_service.rs             |    | |
|  |  +---------------+  |    |  +------------+--------------------+    | |
|  |                     |    |               |                          | |
|  +---------------------+    |  +------------v--------------------+    | |
|                             |  |  Adaptadores                    |    | |
|  +---------------------+    |  |  - lib.rs (comandos Tauri)      |    | |
|  |  Browser (LAN)      |    |  |  - api/handlers (Axum)          |    | |
|  |                     |    |  +---------------------------------+    | |
|  |  +---------------+  |    |                                          | |
|  |  | ServiceProxy  |  |    |  +----------------------------------+    | |
|  |  | (ITransport)  |  |    |  |  Axum Server (puerto 8765)       |    | |
|  |  +------+--------+  |    |  |  - Sirve dist/ estatico          |    | |
|  |         |           |    |  |  - /api/v1/* handlers            |    | |
|  |  +------v--------+  |    |  |  - /ws WebSocket                 |    | |
|  |  |HttpTransport  |--+----+->|  - Auth middleware               |    | |
|  |  | fetch() + WS  |  |    |  +----------------------------------+    | |
|  |  +---------------+  |    |                                          | |
|  +---------------------+    |  +----------------------------------+    | |
|                             |  |  SQLite (WAL)                    |    | |
|                             |  |  plugin-sql (Desktop)            |    | |
|                             |  |  rusqlite (Axum handlers)        |    | |
|                             |  +----------------------------------+    | |
|                             +------------------------------------------+ |
+---------------------------------------------------------------------------+
```

### 1.3 Aclaracion sobre Migracion a Rust

Solo las operaciones que producen escrituras coordinadas en SQLite y que deben ser identicas entre Desktop y Web se mueven a funciones Rust de dominio. Las operaciones de lectura simples (catalogo, historial), la logica de presentacion, y los modulos exclusivos de Desktop (backup, actualizaciones, r2, SQL editor) permanecen donde estan.

---

## 2. Estructura del Proyecto

### 2.1 Convencion de Marcado

- `[CONSERVAR]` - archivo existente sin cambios
- `[MODIFICAR]` - archivo existente que requiere cambios
- `[NUEVO]` - archivo nuevo

### 2.2 Rust - src-tauri/src/

```
src-tauri/src/
+-- main.rs                          [CONSERVAR]
+-- lib.rs                           [MODIFICAR] - delegar a domain/, agregar serve_static
+-- mobile_api.rs                    [MODIFICAR] - lifecycle desacoplado de sesion
+-- backup_cli.rs                    [CONSERVAR]
+-- r2_native.rs                     [CONSERVAR]
|
+-- domain/                          [NUEVO directorio]
|   +-- mod.rs                       [NUEVO] - re-exports
|   +-- db.rs                        [NUEVO] - open_db con WAL+busy_timeout, pool ligero
|   +-- types.rs                     [NUEVO] - SaleInput, TablePayInput, etc. (tipos puros)
|   +-- invoice.rs                   [NUEVO] - next_invoice_number (unico, formato unificado)
|   +-- sale_service.rs              [NUEVO] - confirm_sale(), con stock+sync+audit atomicos
|   +-- table_service.rs             [NUEVO] - pay_order(), cancel_order(), add_items()
|   +-- inventory_service.rs         [NUEVO] - deduct_product_stock(), deduct_addition_stock()
|   +-- sync_service.rs              [NUEVO] - enqueue() para sync_queue
|   +-- audit_service.rs             [NUEVO] - log_audit()
|   +-- print_service.rs             [NUEVO] - build_escpos_bytes(), shared con Tauri y HTTP
|
+-- api/
    +-- mod.rs                       [MODIFICAR] - agregar user_permissions al JWT/AuthUser
    +-- auth.rs                      [MODIFICAR] - eliminar device approval, permisos finos, rate limiting
    +-- sales.rs                     [MODIFICAR] - delegar a domain::sale_service
    +-- tables.rs                    [MODIFICAR] - delegar a domain::table_service, corregir bugs
    +-- catalog.rs                   [CONSERVAR]
    +-- cash.rs                      [CONSERVAR]
    +-- config.rs                    [CONSERVAR]
    +-- dashboard.rs                 [CONSERVAR]
    +-- print.rs                     [NUEVO] - endpoints de impresion HTTP via print_service
```

### 2.3 TypeScript - src/

```
src/
+-- App.tsx                          [MODIFICAR] - deteccion de entorno, inicializacion web
+-- main.tsx                         [CONSERVAR]
|
+-- core/
|   +-- env/
|   |   +-- environment.ts           [NUEVO] - isTauri(), isWeb(), getBaseUrl()
|   +-- transport/
|   |   +-- ITransport.ts            [NUEVO] - contrato comun de comunicacion
|   |   +-- TauriTransport.ts        [NUEVO] - implementacion via invoke()
|   |   +-- HttpTransport.ts         [NUEVO] - implementacion via fetch() + cookie
|   +-- session/
|   |   +-- SessionContext.ts        [CONSERVAR]
|   |   +-- WebSessionContext.ts     [NUEVO] - sesion web via cookie/localStorage
|   +-- auth/
|       +-- WebAuthService.ts        [NUEVO] - login/logout web via HTTP
|
+-- services/                        [NUEVO directorio - proxies compartidos]
|   +-- SaleProxy.ts                 [NUEVO]
|   +-- TableProxy.ts                [NUEVO]
|   +-- CatalogProxy.ts              [NUEVO]
|   +-- PrintProxy.ts                [NUEVO]
|
+-- features/
|   +-- pos/
|   |   +-- SaleService.ts           [CONSERVAR] - Desktop sigue usandolo sin cambios
|   |   +-- PosService.ts            [CONSERVAR]
|   |   +-- PosView.tsx              [MODIFICAR] - usar SaleProxy en lugar de SaleService directo
|   +-- tables/
|   |   +-- TablesView.tsx           [MODIFICAR] - usar TableProxy
|   |   +-- TablesService.ts         [CONSERVAR]
|   +-- history/
|   |   +-- HistoryView.tsx          [MODIFICAR] - usar CatalogProxy para historial
|   +-- home/
|   |   +-- HomeView.tsx             [CONSERVAR / MODIFICAR MENOR]
|   +-- auth/
|   |   +-- AuthService.ts           [CONSERVAR]
|   |   +-- LoginView.tsx            [MODIFICAR] - bifurcar a WebAuthService si isWeb()
|   +-- runtime/
|       +-- PostLoginCoordinator.ts  [MODIFICAR] - no detener servidor en logout
|       +-- WebBootstrap.ts          [NUEVO] - inicializacion para modo navegador
|
+-- web/                             [NUEVO directorio - entrypoint web]
    +-- WebApp.tsx                   [NUEVO]
    +-- WebRouter.tsx                [NUEVO]
    +-- WebLoginPage.tsx             [NUEVO]
```

---

## 3. Servicios Compartidos en Rust (domain/)

### 3.1 domain/db.rs

**Responsabilidad:** Abrir conexiones SQLite con configuracion correcta.

```rust
fn open_db(path: &str) -> Result<Connection, DbError>:
  - PRAGMA journal_mode=WAL
  - PRAGMA busy_timeout=5000
  - PRAGMA foreign_keys=ON
  - PRAGMA synchronous=NORMAL
```

**Momento de sustitucion:** Fase 1, antes de exponer escrituras en LAN.

### 3.2 domain/invoice.rs

**Responsabilidad:** Generar el proximo numero de factura de forma segura y unica.

**Incompatibilidad actual:**
- TypeScript: formato `YYYYMMDD-NNNN`, query `LIKE 'YYYYMMDD%'`
- Rust: formato `YYYY-MM-DD-NNNN`, query `COUNT WHERE created_at >= 'T00:00:00'`

**Propuesta:**
- Formato unificado: `YYYYMMDD-NNNN` (conserva formato Desktop)
- Query: `COUNT WHERE tenant_id=? AND created_at >= 'YYYY-MM-DDT00:00:00.000Z'`
- Generacion dentro de transaccion atomica
- SaleService.ts la llama via `invoke("next_invoice_number")`

**Decision pendiente (D1):** El guion separador en `YYYYMMDD-NNNN` cambia el patron visual respecto a `YYYYMMDD0001`. Confirmar si es aceptable.

### 3.3 domain/sale_service.rs

```rust
domain::sale_service::confirm_sale(
  conn: &Connection,
  input: SaleInput,
) -> Result<SaleResult, SaleError>
```

Flujo interno:
1. Verificar caja abierta
2. Generar invoice_number via domain::invoice
3. BEGIN IMMEDIATE TRANSACTION
4. INSERT sales, sale_items, additions, sauces
5. deduct_product_stock() por cada item
6. deduct_addition_stock() por cada addition
7. INSERT sync_queue (todos los registros)
8. INSERT audit_log
9. COMMIT
10. Broadcast SALE_CREATED

**Consumidores Desktop:** `lib.rs::confirm_sale_command()` (nuevo comando Tauri). `SaleService.ts` delega.
**Consumidores Web:** `api/sales.rs::create_sale()`.

### 3.4 domain/inventory_service.rs

```rust
deduct_product_stock(conn, params: DeductProductParams) -> Result<Vec<StockLogEntry>, DbError>
deduct_addition_stock(conn, params: DeductAdditionParams) -> Result<Vec<StockLogEntry>, DbError>
```

Siempre dentro de una transaccion existente. Incluye logica de `deduct_mode='ask'`, `sale_item_supplies`, y `skipped_reason`.

**Decision pendiente (D4):** Verificar que `product_supplies.deduct_mode` existe en el schema de produccion.

### 3.5 domain/table_service.rs

```rust
pay_order(conn, input: TablePayInput, broadcast_tx) -> Result<SaleResult, TableError>
cancel_order(conn, table_id, user_id, user_name, tenant_id) -> Result<(), DbError>
cancel_client(conn, ...) -> Result<(), DbError>
```

`pay_order` internamente llama `sale_service::confirm_sale()`.
`cancel_order` y `cancel_client` escriben `audit_log` con `user_name` correcto (no vacio).

### 3.6 domain/sync_service.rs

```rust
enqueue(conn, table_name, record_id, action, payload_json) -> Result<(), DbError>
```

Funcion pura que inserta en `sync_queue` dentro de la transaccion de la venta. `SyncService.ts` sigue siendo el que envia a Supabase.

### 3.7 domain/audit_service.rs

```rust
log_audit(conn, tenant_id, user_id, user_name, action, entity_type, entity_id, details) -> Result<(), DbError>
```

### 3.8 domain/print_service.rs

```rust
build_escpos_bytes(lines: &[String]) -> Vec<u8>
send_to_printer(printer_name: &str, data: &[u8]) -> Result<(), PrintError>
print_lines(printer_name: &str, lines: &[String]) -> Result<(), PrintError>
list_printers() -> Result<Vec<String>, PrintError>
```

Extrae la logica de `lib.rs::print_comanda()` y `lib.rs::send_raw_to_printer()`. No depende del `AppHandle`.

**Nuevos endpoints HTTP:**
```
POST /api/v1/print/comanda    - imprime comanda via ESC/POS
POST /api/v1/print/receipt    - imprime recibo via ESC/POS
GET  /api/v1/print/printers   - lista impresoras disponibles
```

### 3.9 Tabla Resumen de Migracion

| Servicio | TypeScript actual | Rust actual | Rust propuesto | Fase |
|----------|-------------------|-------------|----------------|------|
| Conexion DB | plugin-sql | disperso sin config | `domain::db::open_db` | 1 |
| Invoice number | `SaleService.ts:88` | `sales.rs:138` incompatible | `domain::invoice` | 2 |
| Confirmar venta | `SaleService.ts:confirm` | `sales.rs::create_sale` (incompleto) | `domain::sale_service::confirm_sale` | 5 |
| Deducir stock | `SaleService.ts` | ausente | `domain::inventory_service` | 5 |
| Sync queue | `syncQueueRepository` | ausente | `domain::sync_service` | 5 |
| Audit log | `auditService.log` | parcial sin user_name | `domain::audit_service` | 5 |
| Pago de mesa | `TablesView+SaleService` | `pay_order` incompleto | `domain::table_service` | 6 |
| Cancelar orden | `TablesView+plugin-sql` | `cancel_order` user_name="" | `domain::table_service` | 6 |
| Impresion ESC/POS | `invoke("print_comanda")` | `lib.rs::send_raw_to_printer` | `domain::print_service` | 4 |

**Lo que NO se migra a Rust:**
- SyncService.ts (envio a Supabase)
- Generacion de PDF (jsPDF, requiere AppHandle para guardar)
- Backup / R2
- BusinessConfigService
- PosService (catalogo - lectura simple)
- AuthService.ts Desktop

---

## 4. Adaptadores del Frontend

### 4.1 Deteccion de Entorno

```typescript
// src/core/env/environment.ts
export const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const isWeb = (): boolean => !isTauri();
```

`__TAURI_INTERNALS__` es el objeto que Tauri v2 inyecta en el contexto de la webview.

### 4.2 Contrato de Transporte

```typescript
// src/core/transport/ITransport.ts
export interface ITransport {
  confirmSale(input: SaleInput): Promise<SaleResult>;
  getTableOrder(tableId: string): Promise<TableOrder | null>;
  payTableOrder(tableId: string, input: TablePayInput): Promise<SaleResult>;
  addTableItems(tableId: string, input: AddItemsInput): Promise<void>;
  cancelTableOrder(tableId: string): Promise<void>;
}
```

Solo las operaciones que difieren en implementacion entre Desktop y Web entran en `ITransport`.

### 4.3 Implementaciones

```typescript
// TauriTransport.ts
class TauriTransport implements ITransport {
  async confirmSale(input: SaleInput): Promise<SaleResult> {
    return invoke("confirm_sale", { input });
  }
}

// HttpTransport.ts
class HttpTransport implements ITransport {
  async confirmSale(input: SaleInput): Promise<SaleResult> {
    const res = await fetch("/api/v1/sales", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(input),
      credentials: "include",
    });
    if (!res.ok) throw new ApiError(await res.json());
    return res.json();
  }
}
```

### 4.4 Proxies

```typescript
// src/services/SaleProxy.ts
const transport = isTauri() ? new TauriTransport() : new HttpTransport();
export const saleProxy = new SaleProxy(transport);
```

Las vistas llaman `saleProxy.confirmSale()`. No hay `if (isTauri)` en las vistas.

### 4.5 Modulos Exclusivos de Desktop

`WebBootstrap.ts` importa solo lo necesario para el browser. Los modulos Tauri-only (`SyncService`, `BackupScheduler`, etc.) no entran en el arbol de imports del bundle web.

---

## 5. Servidor Web Local

### 5.1 En Desarrollo

```
npm run dev:web
```

Vite apunta a `src/web/main.web.tsx` con proxy al servidor Axum:

```typescript
// vite.config.ts
server: {
  port: 5173,
  proxy: {
    "/api": "http://localhost:8765",
    "/ws": { target: "ws://localhost:8765", ws: true },
  }
}
```

### 5.2 En Produccion

- `npm run build:web` produce `src-tauri/web-dist/`
- `tauri.conf.json` incluye `web-dist/` en `bundle.resources`
- El instalador NSIS lo copia a `%APPDATA%\com.madpost.desktop\web-dist\`
- Axum sirve esta carpeta via `tower-http::ServeDir`

### 5.3 Rutas

```
/api/v1/*  ->  handlers Axum (con prioridad)
/ws        ->  WebSocket
/*         ->  estatico desde web-dist/, fallback a index.html (SPA)
```

### 5.4 Acceso desde Dispositivos

Los dispositivos se conectan a `http://<IP-local>:8765`. El QR codifica esta URL.

**Cambio de IP:** El servidor sigue vinculado a `0.0.0.0:8765`. Cuando la IP cambia, `local_ipv4()` devuelve la nueva IP. El QR debe regenerarse.

**Firewall Windows:** Al iniciar el servidor por primera vez, Windows pregunta si permitir acceso a la red privada. Se debe guiar al usuario a aceptar o agregar la regla manualmente.

**Puerto:** Se mantiene 8765. No hay razon tecnica para cambiarlo.

---

## 6. Ciclo de Vida del Servidor

### 6.1 El Problema Actual

`PostLoginCoordinator.stop()` llama `stop_mobile_api` en cada logout. Ademas, `ApiContext` captura `tenant_id` y compania al momento de `start_api`. Si el tenant cambia, el contexto queda obsoleto.

### 6.2 Nuevo Estado del Servidor

Se separa en dos niveles:

**Nivel proceso (permanente):**
- JWT secret
- Broadcast channel
- Clients map
- Puerto / TcpListener

**Nivel sesion (actualizable sin reiniciar):**
- tenant_id, tenant_name, tenant_address, db_path

```rust
pub struct TenantContext {
    pub tenant_id: String,
    pub tenant_name: String,
    pub tenant_address: String,
    pub db_path: String,
}

pub struct ApiContext {
    pub tenant: Arc<RwLock<TenantContext>>,
    pub jwt_secret: String,
    pub clients: Arc<Mutex<HashMap<String, WsClientInfo>>>,
    pub broadcast_tx: broadcast::Sender<String>,
}
```

### 6.3 Ciclo de Vida Detallado

| Evento | Accion propuesta |
|--------|-----------------|
| Inicio de MadPost (antes de login) | Servidor NO arranca, requiere tenant_id |
| Primer login Desktop | start_mobile_api si mobile_server_enabled=1 |
| Logout Desktop | NO detener servidor. Llamar update_mobile_api_tenant(null). Enviar WS SESSION_REQUIRED |
| Nuevo login Desktop (mismo tenant) | update_mobile_api_tenant restaura contexto |
| Nuevo login Desktop (tenant diferente) | update_mobile_api_tenant actualiza contexto. Invalidar JWTs del tenant anterior |
| Cierre de MadPost | stop_mobile_api. Clientes WS reciben cierre |
| Activar/desactivar modo web | start/stop manual desde UI de configuracion |

### 6.4 Invalidacion de Sesiones por Cambio de Credenciales

Campo `password_changed_at TEXT` en tabla `users`. El JWT incluye `iat`. El middleware verifica `iat > password_changed_at`. Si el password cambio despues de emitir el token, rechaza el request.

---

## 7. Autenticacion y Seguridad

### 7.1 Mecanismo de Sesion

**Recomendacion:** Cookies HttpOnly con `SameSite=Strict`.

| Criterio | JWT en header | Cookie HttpOnly |
|----------|--------------|-----------------|
| Riesgo XSS | Alto (localStorage accesible) | Bajo (HttpOnly inaccessible desde JS) |
| Riesgo CSRF | Bajo | Requiere SameSite=Strict |
| WebSocket | Requiere query param ?token= | Mismo (WS no soporta cookies en handshake) |
| Dispositivos moviles | Funciona | Funciona |

El endpoint `POST /api/v1/auth/login` retorna `Set-Cookie: mp_session=<jwt>; HttpOnly; SameSite=Strict; Path=/`.

### 7.2 Permisos Finos en Servidor

Al hacer login, consultar `user_permissions` y agregar array al JWT claim. Campo `permissions_changed_at` invalida JWTs emitidos antes del cambio.

### 7.3 Sin Aprobacion Individual de Dispositivos

El flujo de `deviceId` pending/approved/revoked se elimina del login web. La tabla `mobile_devices` puede conservarse para auditoria.

### 7.4 Rate Limiting de Login

Contador en memoria en `MobileRuntimeState`: max 5 intentos fallidos por IP en 60 segundos. Responde 429 Too Many Requests.

### 7.5 Credenciales SUPERADMIN

El entrypoint web (`src/web/main.web.tsx`) no importa `AuthService.ts`. Vite no incluye las credenciales hardcodeadas en el bundle web. Las funciones de SUPERADMIN permanecen exclusivamente en el bundle Desktop.

**Recomendacion adicional (fuera de scope de este lote):** Migrar credenciales de SUPERADMIN a hash en DB o variable de entorno en tiempo de compilacion.

### 7.6 HTTPS en Red Local

No se implementa en el MVP. Los browsers modernos no bloquean fetch/WS en HTTP desde IPs de red local. Se documenta que el modo web debe usarse solo en redes de confianza. HTTPS queda como mejora futura.

### 7.7 rand_byte() - Correccion Requerida

La generacion actual del JWT secret usa `SystemTime` + contador atomico. No es CSPRNG. Se reemplaza por `getrandom` crate en Fase 3.

### 7.8 Revocacion de Sesiones

Tabla `revoked_sessions(jti TEXT, revoked_at TEXT)`. El JWT incluye `jti` (UUID). El middleware verifica que el `jti` no este en esta tabla. Limpieza periodica de registros expirados.

---

## 8. Integridad de SQLite

### 8.1 Plugin-sql vs rusqlite

Dos accesores concurrentes a la misma DB:
- `plugin-sql`: conexion persistente del proceso Tauri
- `rusqlite`: una conexion por request HTTP en `spawn_blocking`

Con WAL: multiples lectores sin bloqueo mutuo. Escritor bloquea otros escritores, no lectores.

### 8.2 Configuracion Requerida

```rust
// domain/db.rs - cada conexion rusqlite
PRAGMA journal_mode=WAL;
PRAGMA busy_timeout=5000;
PRAGMA foreign_keys=ON;
PRAGMA synchronous=NORMAL;
```

```typescript
// DatabaseManager.ts - plugin-sql
PRAGMA busy_timeout=5000;
```

### 8.3 Transacciones Atomicas

Toda operacion que toca multiples tablas usa `BEGIN IMMEDIATE`:

```rust
conn.execute_batch("BEGIN IMMEDIATE")?;
// inserts: sale, items, stock, sync_queue, audit_log
conn.execute_batch("COMMIT")?;
```

`IMMEDIATE` adquiere el write lock al inicio, evitando deadlocks.

### 8.4 Generacion de Consecutivos Seguros

`BEGIN IMMEDIATE` previene colisiones de invoice_number:
- Thread A adquiere write lock, hace COUNT, genera "0006", inserta, COMMIT
- Thread B espera, luego COUNT = 6, genera "0007"

Ademas: `UNIQUE(tenant_id, invoice_number)` en tabla `sales` como segunda capa de proteccion.

### 8.5 Prevencion de Cobros Duplicados en Mesas

`pay_order` verifica dentro de `BEGIN IMMEDIATE` que el cliente no fue ya marcado como PAID. Si un segundo request llega mientras el primero esta en transaccion, el segundo espera el lock y luego encuentra el cliente PAID.

### 8.6 Consistencia Completa de una Venta

Una venta consistente requiere actualizacion atomica de:
1. `sales` - INSERT
2. `sale_items` - INSERT (N filas)
3. `sale_item_additions` - INSERT
4. `sale_item_sauces` - INSERT
5. `products.stock` - UPDATE
6. `supplies.stock` - UPDATE
7. `additions.stock` - UPDATE
8. `stock_logs` - INSERT
9. `sale_item_supplies` - INSERT
10. `sync_queue` - INSERT
11. `audit_log` - INSERT

Todo en un `BEGIN IMMEDIATE ... COMMIT`. El error de impresion NO revierte la venta.

---

## 9. Estrategia de Impresion

### 9.1 Arquitectura

```
Desktop:
  PosView/TablesView -> PrintProxy -> TauriTransport
    -> invoke("print_comanda") -> lib.rs -> domain::print_service::print_lines()

Web:
  PosView/TablesView (browser) -> PrintProxy -> HttpTransport
    -> POST /api/v1/print/comanda -> api/print.rs -> domain::print_service::print_lines()
```

La funcion `domain::print_service::print_lines()` es identica en ambos casos.

### 9.2 Formato de Comanda

Los bytes ESC/POS se construyen en `domain::print_service::build_escpos_bytes()`. El formato (bold header, left-align body, cut) se conserva identico al actual.

### 9.3 Formato de Recibo

Recibo ESC/POS para mesas agregado como nuevo formato. Factura PDF permanece exclusiva de Desktop.

### 9.4 Separacion: Error de Impresion vs Error de Venta

Orden de operaciones:
1. COMMIT transaccion de venta
2. Intentar imprimir
3. Retornar resultado al cliente

Si (2) falla, se retorna resultado de (1) con campo `printError` adicional. La venta ya esta registrada.

### 9.5 Reintentos

La respuesta HTTP incluye `{ ok: false, printError: "..." }` si la impresion falla. El frontend muestra el error y ofrece reintentar sin crear una nueva venta.

---

## 10. WebSockets y Sincronizacion

### 10.1 Reutilizacion

El broadcast channel de Tokio, el endpoint `/ws`, y el tracking de clientes se conservan.

### 10.2 Cambios al WS

- Eliminar bypass de auth para loopback. Todas las conexiones requieren `?token=`.
- Identificar conexiones por `connection_id` (UUID) en lugar de IP como clave del HashMap.
- IP se conserva como metadato informativo.

### 10.3 Eventos

| Evento | Emisor | Receptor | Estado |
|--------|--------|----------|--------|
| `TABLE_UPDATED` | Desktop via invoke, handlers Rust | Clientes WS | Existente |
| `SALE_CREATED` | api/sales.rs, nuevo invoke Desktop | Clientes WS | Expandir a Desktop |
| `TENANT_CHANGED` | update_mobile_api_tenant | Clientes WS | Nuevo |
| `SESSION_REQUIRED` | logout Desktop | Clientes WS | Nuevo |
| `ORDER_UPDATED` | tables.rs handlers | Clientes WS | Existente, expandir |

### 10.4 Recuperacion de Eventos Perdidos

No se implementa replay. Al reconectar, el cliente hace query HTTP del estado actual. Suficiente para LAN donde desconexiones son breves.

### 10.5 Reconexion

El cliente web implementa backoff exponencial: 1s, 2s, 4s, 8s, max 30s. Al reconectar re-consulta el estado actual via HTTP.

---

## 11. Perdida de Conexion

### 11.1 Comportamiento

**Deteccion:** Cierre de WS o timeout de ping/pong.

**Aviso:** Banner visible solo al vendedor afectado.

**Conservacion de estado:** Carrito POS en estado React (en memoria). Persistir en `sessionStorage` como medida de ultimo recurso.

**Bloqueo de operaciones mientras sin conexion:**
- Boton "Cobrar" deshabilitado
- Botones de agregar items deshabilitados
- Aviso "Sin conexion al servidor principal"

**Al reconectar:** El cliente hace `GET /api/v1/tables/{id}/order` para obtener estado actual.

**Idempotency keys:** Cada request de escritura incluye un UUID generado en cliente. El servidor verifica si ya proceso ese key antes de insertar.

**No hay DB offline en el movil.** Si el servidor no esta disponible, no se puede registrar nada.

---

## 12. Alcance de Pantallas

### 12.1 Pantallas Web Aprobadas

| Pantalla | Estado | Notas |
|----------|--------|-------|
| Inicio | Alta viabilidad | Agregar ventas-hoy y stock-bajo al summary |
| POS | Media viabilidad | Requiere Fase 5 completa |
| Mesas | Media viabilidad | Ambas vistas (cuadricula y plano). Requiere Fase 6 |
| Historial (read-only) | Alta viabilidad | Solo consultar, filtrar e imprimir. Sin editar/anular/eliminar |
| Mi Perfil | Alta viabilidad | Paridad casi completa ya |

### 12.2 Pantallas Excluidas

Caja, Productos, Inventario, modulos admin: no aparecen en web. Sus reglas de negocio siguen aplicandose cuando son necesarias desde las pantallas aprobadas.

---

## 13. Estrategia de Migracion Progresiva

### 13.1 Principio

Cada fase deja Desktop funcionando identico al estado anterior. Las fases son reversibles.

### 13.2 Fases

**Fase 0: Validacion y Diseno Tecnico** (actual)
- Solo documentacion.

**Fase 1: Infraestructura del Servidor Web**
- Lote 1.1: `domain::db::open_db()` con WAL + busy_timeout. Reemplazar `Connection::open()` en api/. Pragma en DatabaseManager.ts. Vite `build:web`. ServeDir en Axum. bundle.resources en tauri.conf.json.
- Criterio: browser en LAN carga HTML. Desktop funciona igual. DB en modo WAL.

**Fase 2: Arquitectura Compartida**
- Lote 2.1: `domain::invoice` + comando Tauri + modificar SaleService.ts.
- Lote 2.2: `domain::print_service` + api/print.rs.
- Lote 2.3: `Arc<RwLock<TenantContext>>` en ApiContext + desacoplar lifecycle del servidor.

**Fase 3: Autenticacion y Autorizacion**
- Cookies HttpOnly, permisos finos en JWT, rate limiting, eliminar device approval flow, WebAuthService.ts, verificacion por `password_changed_at`.

**Fase 4: Interfaz Base, Inicio y Perfil**
- environment.ts, ITransport, TauriTransport, HttpTransport, WebRouter, HomeView web, HistoryView web (read-only), ProfileView web.

**Fase 5: Punto de Venta Web**
- domain::sale_service completo (stock, sync, audit). Pruebas de regresion. Integracion en api/sales.rs y lib.rs. SaleProxy en PosView.

**Fase 6: Mesas Web**
- domain::table_service. Correccion bug combo parent_map. Correccion user_name en audit. send_comanda con impresion. TableProxy en TablesView.

**Fase 7: Historial Web**
- Filtros avanzados en GET /api/v1/sales. Impresion de recibo ESC/POS.

**Fase 8: Sincronizacion y Concurrencia**
- Idempotency keys. Eventos WS completos. Reconexion con state recovery. Pruebas de carga.

**Fase 9: Seguridad, Produccion y Pruebas Finales**
- Auditoria bundle web (ausencia de credenciales). QR de conexion. Regla Firewall en instalacion. Pruebas en dispositivos fisicos.

---

## 14. Matriz de Operaciones a Migrar

| Operacion | Desktop actual | Web actual | Despues | Fase |
|-----------|---------------|------------|---------|------|
| Crear venta POS | SaleService.ts (completo) | sales.rs (incompleto) | domain::sale_service | 5 |
| Pagar mesa | TablesView+SaleService | tables.rs::pay_order (incompleto) | domain::table_service | 6 |
| Cancelar orden mesa | TablesView+plugin-sql | tables.rs (user_name="") | domain::table_service | 6 |
| Agregar items mesa | TablesView+plugin-sql | tables.rs (bug combo) | domain::table_service (corregido) | 6 |
| Enviar comanda | invoke(print_comanda) | tables.rs (sin impresion) | domain::print_service | 4 |
| Imprimir recibo | invoke(print_comanda) | stub | api/print.rs + domain::print_service | 4 |
| Invoice number | SaleService.ts (formato A) | sales.rs (formato B incompatible) | domain::invoice (formato unificado) | 2 |
| Deducir stock | SaleService.ts | ausente | domain::inventory_service | 5 |
| Sync queue | syncQueueRepository | ausente | domain::sync_service | 5 |
| Audit log | auditService.ts | ausente/incompleto | domain::audit_service | 5 |

---

## 15. Plan de Pruebas

### 15.1 Regresion de Facturacion

1. Crear 10 ventas desde Desktop. Verificar secuencia `YYYYMMDD-0001` a `0010`.
2. Crear 5 ventas desde Web. Verificar secuencia `0011` a `0015`.
3. Crear ventas simultaneas (5 Desktop + 5 Web en paralelo). Verificar que los 10 numeros son unicos.
4. Crear venta a las 23:59:59, otra a las 00:00:01. Verificar que la secuencia reinicia.

### 15.2 Inventario

1. Producto con stock: verificar `products.stock` decrementado y `stock_logs` creado.
2. Producto con insumos: verificar `supplies.stock` decrementado.
3. Insumo con `deduct_mode='ask'` skipeado: verificar `sale_item_supplies.deducted=0`.
4. Adicion con stock: verificar `additions.stock` decrementado.
5. Combo: verificar que todos los hijos decrementan stock.

### 15.3 Concurrencia

1. Dos requests simultaneos de pago para el mismo cliente de mesa: solo uno exitoso.
2. Dos requests simultaneos de creacion de venta POS: ambos exitosos con numeros distintos.
3. Request de escritura con Desktop simultaneamente: busy_timeout evita fallo.

### 15.4 Regresion Desktop

Despues de cada lote que modifica SaleService.ts o comandos Tauri:
1. Crear venta en Desktop. Verificar `sales`, `sale_items`, `sync_queue`, `audit_log`, `stock_logs`.
2. Comparar con snapshot de las mismas tablas creado con version anterior.
3. Verificar que el PDF de factura sigue generandose correctamente.
4. Verificar que la impresora recibe el job ESC/POS.

### 15.5 Permisos

1. SELLER sin `tables.use`: request a `/api/v1/tables/{id}/order/pay` debe retornar 403.
2. SELLER con `pos.use`: request a `/api/v1/sales` debe retornar 200.
3. Token expirado: debe retornar 401.
4. Token con password cambiado despues de emision: debe retornar 401.

---

## 16. Riesgos y Decisiones Pendientes

### 16.1 Decisiones que Requieren Autorizacion

| ID | Decision | Opciones |
|----|----------|---------|
| D1 | Formato de invoice_number | `YYYYMMDD-NNNN` (conserva Desktop con guion) vs otro formato |
| D2 | Sesion web: cookies vs JWT en header | Cookies HttpOnly recomendado |
| D3 | Eliminar flujo de aprobacion de dispositivos | Eliminar del login web; conservar tabla para auditoria |
| D4 | `product_supplies.deduct_mode` existe en schema de produccion? | Verificar antes de Fase 5 |
| D5 | `sale_item_supplies` en que migracion fue agregada? | Verificar en DatabaseManager.ts |

### 16.2 Riesgos Tecnicos

| ID | Riesgo | Severidad | Mitigacion |
|----|--------|-----------|-----------|
| R1 | rand_byte() no es CSPRNG | Media | Reemplazar por getrandom crate en Fase 3 |
| R2 | plugin-sql sin WAL antes que Axum configure WAL | Baja | WAL es persistente en el archivo .db; primera conexion lo establece |
| R3 | Firewall Windows deniega acceso de red | Media | Guiar al usuario; diagnostico en UI |
| R4 | iOS Safari con cookies en HTTP puro | Media | Requiere prueba en dispositivo fisico |
| R5 | Migracion de SaleService.ts a comando Tauri | Alta | Pruebas exhaustivas de regresion antes de desplegar |

---

## 17. Correcciones al Lote 0.1

**Correccion 1:** El Lote 0.1 indicaba que los endpoints de impresion no funcionan porque "no tienen acceso al AppHandle de Tauri". La razon correcta es que `send_raw_to_printer` esta en `lib.rs` y no es accesible desde `api/`. La solucion es mover la funcion a `domain/print_service.rs` que si es accesible desde ambos contextos.

**Correccion 2:** El Lote 0.1 indicaba "conexion larga plugin-sql + conexiones cortas rusqlite" como el riesgo principal de concurrencia. El riesgo real es escritor-contra-escritor sin `busy_timeout`. Con WAL, lectores nunca bloquean escritores.

**Correccion 3:** Las estimaciones de lineas de codigo del Lote 0.1 eran arbitrarias y se eliminan. La complejidad se mide por operaciones de migracion y fases, no por conteo de lineas.

---

## 18. Plan Detallado del Lote 1.1

### 18.1 Alcance

Cambios de infraestructura sin riesgo para el flujo de ventas Desktop.

### 18.2 Archivos Involucrados

| Archivo | Cambio |
|---------|--------|
| `src-tauri/src/domain/mod.rs` | NUEVO - modulo vacio con re-exports |
| `src-tauri/src/domain/db.rs` | NUEVO - `open_db()` con WAL + busy_timeout |
| `src-tauri/src/api/auth.rs` | MODIFICAR - usar `domain::db::open_db()` |
| `src-tauri/src/api/sales.rs` | MODIFICAR - usar `domain::db::open_db()` |
| `src-tauri/src/api/tables.rs` | MODIFICAR - usar `domain::db::open_db()` |
| `src-tauri/src/api/catalog.rs` | MODIFICAR - usar `domain::db::open_db()` |
| `src-tauri/src/api/cash.rs` | MODIFICAR - usar `domain::db::open_db()` |
| `src-tauri/src/api/config.rs` | MODIFICAR - usar `domain::db::open_db()` |
| `src-tauri/src/api/dashboard.rs` | MODIFICAR - usar `domain::db::open_db()` |
| `src-tauri/src/mobile_api.rs` | MODIFICAR - agregar ServeDir |
| `src-tauri/src/lib.rs` | MODIFICAR - agregar `mod domain` |
| `src-tauri/Cargo.toml` | MODIFICAR - tower-http con feature ServeDir si falta |
| `src-tauri/tauri.conf.json` | MODIFICAR - bundle.resources |
| `src/infrastructure/sqlite/DatabaseManager.ts` | MODIFICAR - pragma busy_timeout |
| `src/web/main.web.tsx` | NUEVO - placeholder "En construccion" |
| `vite.config.ts` | MODIFICAR - modo build:web |

### 18.3 Pruebas del Lote 1.1

1. Compilar Desktop y abrir MadPost. Crear una venta. Verificar funcionamiento identico al estado actual.
2. Habilitar servidor web en configuracion. Abrir `http://localhost:8765` en browser. Debe mostrar el placeholder.
3. Acceder desde otro dispositivo en la LAN. Debe mostrar el mismo placeholder.
4. Verificar en SQLite: `PRAGMA journal_mode;` debe retornar `wal`.
5. Verificar que las rutas `/api/v1/*` siguen respondiendo correctamente.

### 18.4 Criterio de Aceptacion

- Desktop funciona identico al estado anterior.
- Browser en LAN carga una pagina HTML desde el servidor Axum.
- DB en modo WAL.
- Rutas API funcionan correctamente.

### 18.5 Estrategia de Reversion

- Restaurar `rusqlite::Connection::open()` en `api/*.rs`
- Eliminar `ServeDir` del router en `mobile_api.rs`
- Eliminar el pragma del `DatabaseManager.ts`
- El Desktop queda en estado anterior sin efectos secundarios
