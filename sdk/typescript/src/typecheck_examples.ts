// Compiled assertions about the public wire contract; no runtime execution.
import type {AzumsClient} from './index.js';
export function examples(client:AzumsClient,binding:string){
 const valid={body:{customer_reference:'customer_3920',network_id:'solana-mainnet' as const,binding_id:binding},idempotencyKey:'customer_3920_sol_v1'};
 void client.request('post_v1_organizations_org_wallets',valid);
 // @ts-expect-error Every wallet create requires an explicit stable key.
 void client.request('post_v1_organizations_org_wallets',{body:valid.body});
 // @ts-expect-error A network symbol is not an exact network identifier.
 void client.request('post_v1_organizations_org_wallets',{...valid,body:{...valid.body,network_id:'SOL'}});
 // @ts-expect-error Human invoice closing is deliberately excluded from the scoped SDK.
 void client.request('post_v1_organizations_org_billing_invoices',{body:{expected_revision:0}});
 // @ts-expect-error Asset base units cannot be JavaScript numbers.
 void client.request('post_v1_organizations_org_payouts',{idempotencyKey:'payout_example_001',body:{wallet_id:binding,merchant_reference:'supplier_3920',asset_id:'USDC_SOL',asset_version:'2026-11-12.1',recipient_reference:'fixture_wallet_vendor',amount_raw:1,max_fee_raw:'5000',scenario:'success'}});
}
