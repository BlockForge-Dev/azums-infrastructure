-- Explicitly granted cross-organization record visibility. Existing staff grants
-- retain their prior overview-only scope until a host operator authorizes this.
ALTER TABLE iam_staff_access ADD COLUMN platform_read boolean NOT NULL DEFAULT false;
