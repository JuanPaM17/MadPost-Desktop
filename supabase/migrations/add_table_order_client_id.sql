-- =============================================================================
-- MadPost - Agregar table_order_client_id a table_order_items en Supabase
-- Ejecutar en: Supabase Dashboard > SQL Editor
-- =============================================================================

ALTER TABLE table_order_items ADD COLUMN IF NOT EXISTS table_order_client_id UUID REFERENCES table_order_clients(id);
