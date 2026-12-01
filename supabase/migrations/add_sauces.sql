-- Sauces: free toppings with a configurable global max per sale.
-- No price, no stock control. Linked to sale_items and table_order_items.

-- Catalog of sauces per tenant
CREATE TABLE IF NOT EXISTS sauces (
    id          UUID PRIMARY KEY,
    tenant_id   UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    active      BOOLEAN NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ,
    updated_at  TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_sauces_tenant ON sauces(tenant_id, active);

ALTER TABLE sauces ENABLE ROW LEVEL SECURITY;
CREATE POLICY "tenant_read_sauces" ON sauces
    FOR SELECT USING (tenant_id::text = auth.jwt()->>'tenant_id');

-- Sauces applied to direct-sale items
CREATE TABLE IF NOT EXISTS sale_item_sauces (
    id              UUID PRIMARY KEY,
    sale_item_id    UUID NOT NULL REFERENCES sale_items(id) ON DELETE CASCADE,
    sauce_id        UUID NOT NULL REFERENCES sauces(id),
    sauce_name      TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sale_item_sauces_item ON sale_item_sauces(sale_item_id);

ALTER TABLE sale_item_sauces ENABLE ROW LEVEL SECURITY;
CREATE POLICY "tenant_read_sale_item_sauces" ON sale_item_sauces
    FOR SELECT USING (
        sale_item_id IN (
            SELECT id FROM sale_items WHERE sale_id IN (
                SELECT id FROM sales WHERE tenant_id::text = auth.jwt()->>'tenant_id'
            )
        )
    );

-- Sauces applied to table order items
CREATE TABLE IF NOT EXISTS table_order_item_sauces (
    id                      UUID PRIMARY KEY,
    table_order_item_id     UUID NOT NULL REFERENCES table_order_items(id) ON DELETE CASCADE,
    sauce_id                UUID NOT NULL REFERENCES sauces(id),
    sauce_name              TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_table_order_item_sauces_item ON table_order_item_sauces(table_order_item_id);

ALTER TABLE table_order_item_sauces ENABLE ROW LEVEL SECURITY;
CREATE POLICY "tenant_read_table_order_item_sauces" ON table_order_item_sauces
    FOR SELECT USING (
        table_order_item_id IN (
            SELECT id FROM table_order_items WHERE table_order_id IN (
                SELECT id FROM table_orders WHERE tenant_id::text = auth.jwt()->>'tenant_id'
            )
        )
    );

-- New columns
ALTER TABLE categories ADD COLUMN IF NOT EXISTS show_sauces BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE tenants    ADD COLUMN IF NOT EXISTS max_sauces  INTEGER NOT NULL DEFAULT 3;
