-- RPC: elimina TODOS los datos de todas las tablas en orden FK correcto (hijos antes que padres).
-- No filtra por tenant — borra todo sin excepcion.
-- NO borra tenants ni licenses.
-- Usar para reset total de la base de datos en Supabase.
CREATE OR REPLACE FUNCTION delete_all_data()
RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
  -- 1. Romper FKs circulares en table_order_items
  UPDATE table_order_items SET table_order_client_id = NULL;
  UPDATE table_order_items SET combo_table_order_item_id = NULL;

  -- 2. Hojas de table_orders
  DELETE FROM table_order_item_additions;
  DELETE FROM table_order_item_sauces;
  DELETE FROM table_order_items;
  DELETE FROM table_order_clients;

  -- 3. Hojas de sales
  DELETE FROM sale_item_additions;
  DELETE FROM sale_item_sauces;
  DELETE FROM sale_items;

  -- 4. Hojas de products/additions/combos
  DELETE FROM combo_items;
  DELETE FROM product_supplies;
  DELETE FROM product_options;
  DELETE FROM discounts;

  -- 5. Tablas padre en orden correcto
  DELETE FROM stock_logs;
  DELETE FROM table_orders;
  DELETE FROM sales;
  DELETE FROM cash_expenses;
  DELETE FROM cash_sessions;
  DELETE FROM restaurant_tables;
  DELETE FROM combos;
  DELETE FROM supplies;
  DELETE FROM sauces;
  DELETE FROM additions;
  DELETE FROM products;
  DELETE FROM categories;
  DELETE FROM delivery_types;
  DELETE FROM users;
  -- tenants y licenses NO se tocan
END;
$$;
