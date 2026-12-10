import { expect, it } from "vitest";
import type { NativeWallet } from "@/api/native-wallets";
import {
  displayWalletAmount,
  observedWalletAssets,
  validWalletAddress,
} from "./wallet-display";

const support = {
  networks: ["solana_devnet", "base_sepolia"],
  assets: ["USDC", "TEST_USDT"],
};
function wallet(): NativeWallet {
  return {
    id: "11111111-1111-4111-8111-111111111111",
    enrollment_id: "22222222-2222-4222-8222-222222222222",
    customer_reference: "isolated",
    network: "solana_devnet",
    address: "9GVKmaH1x7mMVjxb6uyGDMjmx4ddFeBSw4XHNhmS5tS2",
    state: "connected",
    ownership_verified: true,
    credential_id: "public",
    observed_at: null,
    testnet: true,
    ledger_credit_created: false,
    observation: null,
  };
}
function observed(): NativeWallet {
  const w = wallet();
  w.observation = {
    provider: "alchemy",
    network: w.network,
    address: w.address,
    assets: [
      {
        symbol: "SOL",
        raw: "1",
        decimals: 9,
        decimal: "999",
        token_identifier: null,
        spendable_raw: null,
      },
      {
        symbol: "USDC",
        raw: "900719925474099312345678",
        decimals: 6,
        decimal: "999",
        token_identifier: "public-test-mint",
        spendable_raw: null,
      },
    ],
    finality: "single_provider_reported_finalized",
    atomic_snapshot: false,
    isolated_test_data: false,
    ledger_credit_created: false,
    testnet: true,
  };
  return w;
}

it("keeps exact raw native and token units beyond JavaScript's safe integer limit", () => {
  const amounts = observedWalletAssets(observed(), support);
  expect(
    amounts.map((a) => [a.symbol, displayWalletAmount(a.raw, a.decimals)]),
  ).toEqual([
    ["USDC", "900719925474099312.345678"],
    ["SOL", "0.000000001"],
  ]);
});
it("never displays another wallet's observation or an undeclared network", () => {
  const w = observed();
  w.observation!.address = "11111111111111111111111111111111";
  expect(observedWalletAssets(w, support)).toEqual([]);
  w.observation!.address = w.address;
  w.observation!.network = "base_sepolia";
  expect(observedWalletAssets(w, support)).toEqual([]);
  expect(
    observedWalletAssets(observed(), { ...support, networks: [] }),
  ).toEqual([]);
});
it("refuses mismatched units and duplicate symbols rather than adding misleading balances", () => {
  const w = observed();
  w.observation!.assets[0]!.decimals = 6;
  w.observation!.assets.push({ ...w.observation!.assets[1]! });
  expect(observedWalletAssets(w, support)).toEqual([]);
});
it("validates public address bytes before producing a receiving QR", () => {
  const w = wallet();
  expect(validWalletAddress(w)).toBe(true);
  w.address = "1".repeat(33);
  expect(validWalletAddress(w)).toBe(false);
  w.address = "https://invalid.example/request";
  expect(validWalletAddress(w)).toBe(false);
  w.network = "base_sepolia";
  w.address = "0x" + "12".repeat(20);
  expect(validWalletAddress(w)).toBe(true);
  w.address += "00";
  expect(validWalletAddress(w)).toBe(false);
});
