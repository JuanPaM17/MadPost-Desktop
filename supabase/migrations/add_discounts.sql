-- ============================================================
-- MadPost: Migracion de descuentos por producto
-- Ejecutar en Supabase SQL Editor con privilegios de service_role
-- ============================================================

-- ===== 1. TABLA discounts =====

CREATE TABLE IF NOT EXISTS discounts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id),
    product_id UUID NOT NULL REFERENCES products(id),
    discount_type TEXT NOT NULL CHECK(discount_type IN ('PERCENT','FIXED_PRICE')),
    discount_value DOUBLE PRECISION NOT NULL,
    active BOOLEAN NOT NULL DEFAULT true,
    start_date TIMESTAMPTZ,
    end_date TIMESTAMPTZ,
    created_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_discounts_tenant  ON discounts(tenant_id);
CREATE INDEX IF NOT EXISTS idx_discounts_product ON discounts(product_id);

-- ===== 2. RLS =====

ALTER TABLE discounts ENABLE ROW LEVEL SECURITY;

CREATE POLICY "tenant_read_discounts" ON discounts
    FOR SELECT TO authenticated
    USING (tenant_id::text = auth.jwt()->>'tenant_id');

CREATE POLICY "service_role_discounts" ON discounts
    FOR ALL TO service_role
    USING (true) WITH CHECK (true);

-- ===== 3. Columnas original_unit_price =====

ALTER TABLE sale_items         ADD COLUMN IF NOT EXISTS original_unit_price DOUBLE PRECISION;
ALTER TABLE table_order_items  ADD COLUMN IF NOT EXISTS original_unit_price DOUBLE PRECISION;

-- ===== 4. RPC delete_discount =====

CREATE OR REPLACE FUNCTION delete_discount(p_discount_id UUID)
RETURNS void AS $$
BEGIN
    DELETE FROM discounts WHERE id = p_discount_id;
END;
$$ LANGUAGE plpgsql SECURITY DEFINER;

REVOKE ALL ON FUNCTION delete_discount(UUID) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION delete_discount(UUID) TO service_role;

-- ===== 5. Actualizar delete_tenant_data =====
-- Agregar esta linea ANTES de "DELETE FROM products" en la funcion delete_tenant_data:
--
--   DELETE FROM discounts WHERE tenant_id = p_tenant_id;
--
-- Ejemplo de la seccion completa (ajustar al orden existente):
--
-- CREATE OR REPLACE FUNCTION delete_tenant_data(p_tenant_id UUID)
-- RETURNS void AS $$
-- BEGIN
--     ...
--     DELETE FROM discounts            WHERE tenant_id = p_tenant_id;
--     DELETE FROM product_options      WHERE product_id IN (SELECT id FROM products WHERE tenant_id = p_tenant_id);
--     DELETE FROM products             WHERE tenant_id = p_tenant_id;
--     ...
-- END;
-- $$ LANGUAGE plpgsql SECURITY DEFINER;

-- ===== 6. Actualizar delete_product =====
-- Agregar esta linea ANTES de "DELETE FROM product_options" en la funcion delete_product:
--
--   DELETE FROM discounts WHERE product_id = p_product_id;
--
-- Ejemplo:
--
-- CREATE OR REPLACE FUNCTION delete_product(p_product_id UUID)
-- RETURNS void AS $$
-- BEGIN
--     DELETE FROM discounts       WHERE product_id = p_product_id;
--     DELETE FROM product_options WHERE product_id = p_product_id;
--     DELETE FROM products        WHERE id = p_product_id;
-- END;
-- $$ LANGUAGE plpgsql SECURITY DEFINER;
