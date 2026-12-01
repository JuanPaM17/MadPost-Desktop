-- =============================================================================
-- MadPost - Crear tabla stock_logs en Supabase
-- Ejecutar en: Supabase Dashboard > SQL Editor
-- =============================================================================

CREATE TABLE IF NOT EXISTS stock_logs (
    id          UUID PRIMARY KEY,
    tenant_id   UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    user_id     UUID REFERENCES users(id),
    user_name   TEXT,
    item_type   TEXT NOT NULL,
    item_id     TEXT NOT NULL,
    item_name   TEXT NOT NULL,
    delta       NUMERIC NOT NULL,
    stock_before NUMERIC,
    stock_after  NUMERIC,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_stock_logs_tenant ON stock_logs(tenant_id, created_at DESC);

ALTER TABLE stock_logs ENABLE ROW LEVEL SECURITY;

CREATE POLICY "tenant_read_stock_logs" ON stock_logs
    FOR SELECT USING (tenant_id::text = auth.jwt()->>'tenant_id');
