-- An EOA cannot impose an on-chain cap on future L1/operator fees.
-- Existing policies retain their original lack of informed consent.
ALTER TABLE native_transfer_policies ADD COLUMN base_fee_estimates_acknowledged boolean NOT NULL DEFAULT false;
