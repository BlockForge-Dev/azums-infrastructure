export const devTabs = [
  {
    label: "Wallet capabilities \u00b7 REST",
    code: "GET /v1/organizations/{org}/wallets/capabilities\n\n// The Rust backend checks current permissions.\n// This example does not submit a financial operation.",
  },
  {
    label: "Wallet balances \u00b7 REST",
    code: "GET /v1/organizations/{org}/wallets/{wallet}/balances\n\n// The Rust backend checks current permissions.\n// This example does not submit a financial operation.",
  },
  {
    label: "Billing history \u00b7 REST",
    code: "GET /v1/organizations/{org}/billing/receipts\n\n// The Rust backend checks current permissions.\n// This example does not submit a financial operation.",
  },
  {
    label: "API contract \u00b7 REST",
    code: "GET /openapi.json\n\n// The Rust backend checks current permissions.\n// This example does not submit a financial operation.",
  },
];
