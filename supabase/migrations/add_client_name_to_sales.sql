-- =============================================================================
-- MadPost - Agregar client_name a tabla sales en Supabase
-- Ejecutar en: Supabase Dashboard > SQL Editor
-- =============================================================================

ALTER TABLE sales ADD COLUMN IF NOT EXISTS client_name TEXT;
