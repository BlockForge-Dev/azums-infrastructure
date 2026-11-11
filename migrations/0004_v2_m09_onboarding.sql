-- Declared sandbox data and simulated review only. Never a production approval.
CREATE TABLE organization_onboarding (
    organization_id uuid PRIMARY KEY REFERENCES organizations(id),
    revision bigint NOT NULL DEFAULT 0 CHECK (revision >= 0),
    profile_revision bigint NOT NULL DEFAULT 0 CHECK (profile_revision >= 0),
    business_name text CHECK (char_length(business_name) BETWEEN 2 AND 120),
    country_code text CHECK (country_code ~ '^[A-Z]{2}$'),
    business_model text CHECK (business_model IN ('payment_fintech','merchant_platform','business_payouts','other')),
    sandbox_notice_version text CHECK (sandbox_notice_version='sandbox-onboarding-v1'),
    acknowledged_by uuid REFERENCES iam_users(id),
    selected_plan_id text CHECK (selected_plan_id IN ('sandbox_free','evaluation')),
    plan_catalog_version text CHECK (plan_catalog_version='sandbox-catalog-v1'),
    plan_selected_by uuid REFERENCES iam_users(id),
    current_submission_id uuid,
    updated_at timestamptz NOT NULL DEFAULT now()
);
INSERT INTO organization_onboarding(organization_id) SELECT id FROM organizations;
CREATE TABLE iam_kyb_submissions (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations(id),
    profile_revision bigint NOT NULL,
    snapshot jsonb NOT NULL,
    submitted_by uuid NOT NULL REFERENCES iam_users(id),
    status text NOT NULL CHECK (status IN ('submitted','in_review','fixture_approved','fixture_rejected')),
    source text NOT NULL DEFAULT 'local_fixture' CHECK (source='local_fixture'),
    case_ref text CHECK (case_ref ~ '^fixture_case_[A-Za-z0-9_]{1,48}$'),
    created_at timestamptz NOT NULL DEFAULT now(),
    reviewed_at timestamptz,
    UNIQUE (organization_id,id),
    UNIQUE (organization_id,profile_revision)
);
ALTER TABLE organization_onboarding ADD FOREIGN KEY (organization_id,current_submission_id)
    REFERENCES iam_kyb_submissions(organization_id,id);
CREATE FUNCTION iam_kyb_snapshot_immutable() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.id IS DISTINCT FROM OLD.id OR NEW.organization_id IS DISTINCT FROM OLD.organization_id
       OR NEW.profile_revision IS DISTINCT FROM OLD.profile_revision OR NEW.snapshot IS DISTINCT FROM OLD.snapshot
       OR NEW.submitted_by IS DISTINCT FROM OLD.submitted_by OR NEW.created_at IS DISTINCT FROM OLD.created_at
       OR NEW.source IS DISTINCT FROM OLD.source THEN
       RAISE EXCEPTION 'sandbox KYB submission identity and snapshot are immutable';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER iam_kyb_snapshot_guard BEFORE UPDATE ON iam_kyb_submissions
    FOR EACH ROW EXECUTE FUNCTION iam_kyb_snapshot_immutable();
