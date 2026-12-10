import type { NativeWallet } from "@/api/native-wallets";
import { formatUnits } from "@/api/amounts";

type Support = { networks: readonly string[]; assets: readonly string[] };
const decimals = { SOL: 9, ETH: 18, USDC: 6, TEST_USDT: 6 } as const;

export function observedWalletAssets(wallet: NativeWallet, support?: Support) {
  const observation = wallet.observation;
  if (
    !support?.networks.includes(wallet.network) ||
    !observation ||
    observation.network !== wallet.network ||
    observation.address !== wallet.address
  )
    return [];
  const native = wallet.network === "solana_devnet" ? "SOL" : "ETH";
  return observation.assets
    .filter(
      (asset) =>
        asset.decimals === decimals[asset.symbol] &&
        (asset.symbol === native ||
          ((asset.symbol === "USDC" ||
            (asset.symbol === "TEST_USDT" && observation.isolated_test_data)) &&
            support.assets.includes(asset.symbol))),
    )
    .filter(
      (asset, _index, all) =>
        all.filter((other) => other.symbol === asset.symbol).length === 1,
    )
    .sort((a, b) => (a.symbol === "USDC" ? -1 : b.symbol === "USDC" ? 1 : 0));
}

export function displayWalletAmount(raw: string, precision: number) {
  return formatUnits(raw, precision)
    .replace(/(\.\d*?)0+$/, "$1")
    .replace(/\.$/, "");
}

// The QR is a public address, not a payment order or an amount request.
export function validWalletAddress(wallet: NativeWallet) {
  if (wallet.network === "base_sepolia")
    return /^0x[0-9a-fA-F]{40}$/.test(wallet.address);
  if (!/^[1-9A-HJ-NP-Za-km-z]{32,44}$/.test(wallet.address)) return false;
  const alphabet = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
  let value = 0n;
  for (const char of wallet.address)
    value = value * 58n + BigInt(alphabet.indexOf(char));
  let length = 0;
  for (; value > 0n; value >>= 8n) length++;
  const zeros =
    wallet.address.length - wallet.address.replace(/^1+/, "").length;
  return length + zeros === 32;
}
