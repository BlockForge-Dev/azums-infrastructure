# Solana Pay checkout

The public checkout now uses a Solana Pay **transaction request** for Solana Devnet USDC. This allows the backend to specify the actual receiving token account, including an account that is not an associated token account. Solana Pay transfer-request recipients must be wallet owners, so the receiving token account is never substituted into that format. See the [Solana Pay specification](https://docs.solanapay.com/spec) and the [Solana Foundation transaction-request example](https://github.com/solana-foundation/developer-content/blob/main/content/courses/solana-pay/solana-pay.md).

## Flow

1. The QR contains `solana:https://staging.getazums.com/v1/native-checkout/{token}/solana-pay`. Its unguessable token identifies the backend order; it contains no sample address or asserted payment result.
2. The wallet's GET reads the merchant label, explicit Devnet label and Azums icon. The order must still be payable.
3. The wallet POSTs its public account. Rust reads the order's remaining amount and permanently assigned receiving account. Alchemy verifies the Devnet identity, discovers an existing spendable payer USDC account, checks both exact token accounts and prepares a TransferChecked instruction. The payer must have Devnet SOL for the network fee. No account is created or funded.
4. Rust rechecks the order after provider reads. A review hold, changed obligation, paid/overpaid/late/expired status or elapsed backend expiry closes preparation. The returned base64 wire transaction contains an absent payer signature and the exact remaining USDC amount/destination. It is not a verified or submitted transaction.
5. The payer wallet reviews, signs and submits independently. Azums neither signs nor broadcasts this payer offer. An unsigned Solana Pay wallet can refresh its blockhash under the standard; the offer is not a frozen Azums payout or an economic dispatch reservation.
6. Existing genuine deposit observation determines the actual order status. A redirect, transaction request, QR scan, wallet acknowledgment or signature placeholder confirms nothing. Multiple payers, repeated payer approvals and transfers after expiry remain possible; partial/late/overpayment classification handles their observed effects without crediting a customer ledger or claiming fulfillment.

Public GET/POST/OPTIONS CORS is restricted to this exact callback. API credentials are rejected, cookies provide no authorization, fixed proxy ingress remains required for real requests, requests are bounded, and preparation is rate-limited per client and globally. Tenant financial operations retain their existing origin, CSRF, MFA, scope, signing and policy controls. Mainnet execution remains disabled.

The TypeScript checkout independently decodes the actual backend response and rejects a Solana Pay payload for another token. It preserves the Lovable screen, shows the wallet link and generates an independently decodable QR from the backend payload. Direct token-account instructions remain available with their correct label.

## Local evidence

- Rust rejects wrong assets/networks, zero/noncanonical remaining amounts, review holds and closed/expired obligations.
- Unsigned wire placeholders cannot pass the native customer signature verifier.
- Disposable PostgreSQL and actual HTTP handlers validate public metadata, restricted CORS, credential rejection, unchanged financial CSRF and partial-payment remaining amounts. Eighteen native responses pass OpenAPI validation in `.local/commercial-qa/c84a91b5a536`.
- Five checkout UI tests pass, including independent QR decoding and rejection of a substituted checkout.

These are local protocol/storage/browser checks. Genuine RPC discovery, an external wallet application, funded payer demonstrations and hosted acceptance have not been exercised in this change. No provider request or fund movement was made by these tests.
