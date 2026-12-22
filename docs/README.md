# docs/

Documentacion tecnica del proyecto MadPost Desktop - Modo Web Local.

## Estructura

```
docs/
+-- auditoria/
|   +-- lote-0.1-auditoria-tecnica.md   Auditoria tecnica profunda del HTTP API existente
+-- diseno/
|   +-- lote-0.2-diseno-tecnico.md      Diseno tecnico definitivo de la arquitectura web local
+-- README.md                            Este archivo
```

## Fases del proyecto

| Fase | Descripcion | Estado |
|------|-------------|--------|
| 0 | Validacion y diseno tecnico | Completada (Lotes 0.1 y 0.2) |
| 1 | Infraestructura del servidor web | Pendiente autorizacion |
| 2 | Arquitectura compartida (domain/) | Pendiente |
| 3 | Autenticacion y autorizacion | Pendiente |
| 4 | Interfaz base, Inicio y Perfil | Pendiente |
| 5 | Punto de venta web | Pendiente |
| 6 | Mesas web | Pendiente |
| 7 | Historial web | Pendiente |
| 8 | Sincronizacion y concurrencia | Pendiente |
| 9 | Seguridad, produccion y pruebas finales | Pendiente |

## Decisiones pendientes de autorizacion

Antes de iniciar el Lote 1.1 se requiere respuesta a las siguientes preguntas:

- **D1:** Es aceptable cambiar el formato de invoice_number de `YYYYMMDD0001` a `YYYYMMDD-0001`?
- **D2:** Se confirma uso de cookies HttpOnly en lugar de JWT en header para el modo web?
- **D3:** Se confirma eliminar el flujo de aprobacion de dispositivos del login web?
- **D4:** La columna `product_supplies.deduct_mode` existe en el schema de produccion?
- **D5:** La tabla `sale_item_supplies` en que migracion de DatabaseManager.ts fue agregada?
