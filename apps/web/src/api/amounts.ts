// Token raw units, USD minor, lamports and wei remain separate at call sites.
export function parseUnits(input: string, decimals: number): string {
  if (
    !Number.isInteger(decimals) ||
    decimals < 0 ||
    decimals > 36 ||
    input.length > 100 ||
    !/^(0|[1-9][0-9]*)(\.[0-9]+)?$/.test(input)
  )
    throw new Error("Enter an exact non-negative decimal amount");
  const [whole = "", fraction = ""] = input.split(".");
  if (fraction.length > decimals)
    throw new Error(`This asset supports ${decimals} decimal places`);
  return (
    BigInt(whole) * 10n ** BigInt(decimals) +
    BigInt(fraction.padEnd(decimals, "0") || "0")
  ).toString();
}
export function formatUnits(raw: string, decimals: number): string {
  if (
    !/^(0|[1-9][0-9]*)$/.test(raw) ||
    raw.length > 100 ||
    !Number.isInteger(decimals) ||
    decimals < 0 ||
    decimals > 36
  )
    throw new Error("Invalid raw amount");
  if (!decimals) return raw;
  const padded = raw.padStart(decimals + 1, "0");
  return `${padded.slice(0, -decimals)}.${padded.slice(-decimals)}`;
}
export function formatUsdMinor(raw: string): string {
  return `$${formatUnits(raw, 2)}`;
}
