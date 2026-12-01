-- Floors and walls support for restaurant_tables.
-- type: TABLE (default) or WALL (decorative element, no orders).
-- floor: integer floor number, default 1.

ALTER TABLE restaurant_tables ADD COLUMN IF NOT EXISTS type  TEXT NOT NULL DEFAULT 'TABLE' CHECK(type IN ('TABLE','WALL'));
ALTER TABLE restaurant_tables ADD COLUMN IF NOT EXISTS floor INTEGER NOT NULL DEFAULT 1;
