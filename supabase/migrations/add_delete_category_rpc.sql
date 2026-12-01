-- RPC: delete_category(p_category_id UUID)
-- Called by DeleteSyncService to remove a category from Supabase.
-- Only called when the category has no products at all (validated in the desktop app).
-- As a safety net, nulls category_id on any orphan products before deleting.
-- Idempotent: deleting a non-existent category is a no-op.

CREATE OR REPLACE FUNCTION delete_category(p_category_id UUID)
RETURNS void
LANGUAGE plpgsql
SECURITY DEFINER
AS $$
BEGIN
    UPDATE products SET category_id = NULL WHERE category_id = p_category_id;
    DELETE FROM categories WHERE id = p_category_id;
END;
$$;

REVOKE ALL ON FUNCTION delete_category(UUID) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION delete_category(UUID) TO authenticated;
GRANT EXECUTE ON FUNCTION delete_category(UUID) TO service_role;
