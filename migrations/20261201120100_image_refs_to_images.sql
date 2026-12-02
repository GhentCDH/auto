-- The free-text image_refs (JSON) is replaced by links to images. Keep the old values for
-- the startup backfill (src/images/backfill.rs), then drop the columns.
CREATE TABLE image_ref_backfill (
    owner_type TEXT NOT NULL, -- application or service
    owner_id TEXT NOT NULL,
    value TEXT NOT NULL
);

INSERT INTO image_ref_backfill (owner_type, owner_id, value)
SELECT 'application', id, image_refs FROM application
WHERE image_refs IS NOT NULL AND trim(image_refs) NOT IN ('', '[]');

INSERT INTO image_ref_backfill (owner_type, owner_id, value)
SELECT 'service', id, image_refs FROM service
WHERE image_refs IS NOT NULL AND trim(image_refs) NOT IN ('', '[]');

ALTER TABLE application DROP COLUMN image_refs;
ALTER TABLE service DROP COLUMN image_refs;
