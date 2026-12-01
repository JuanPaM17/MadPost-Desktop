-- Add collected_by fields to sales table
-- collected_by_user_id: who processed the payment (may differ from user_id when a different seller closed the table)
-- collected_by_display_name: snapshot of display_name at time of sale
ALTER TABLE sales ADD COLUMN IF NOT EXISTS collected_by_user_id TEXT;
ALTER TABLE sales ADD COLUMN IF NOT EXISTS collected_by_display_name TEXT;
