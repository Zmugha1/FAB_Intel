-- FAB Intel vendor directory in the owner's own columns (her Preferred Vendors sheet): website,
-- the contact there, what they sell, whether they warehouse in the USA, decoration type and the
-- ASI number, beside the purchase order lines and terms already kept.
ALTER TABLE ext_fab_vendor ADD COLUMN website TEXT NOT NULL DEFAULT '';
ALTER TABLE ext_fab_vendor ADD COLUMN contact TEXT NOT NULL DEFAULT '';
ALTER TABLE ext_fab_vendor ADD COLUMN products TEXT NOT NULL DEFAULT '';
ALTER TABLE ext_fab_vendor ADD COLUMN us_warehouse TEXT NOT NULL DEFAULT '';
ALTER TABLE ext_fab_vendor ADD COLUMN decoration_type TEXT NOT NULL DEFAULT '';
ALTER TABLE ext_fab_vendor ADD COLUMN asi_number TEXT NOT NULL DEFAULT '';
