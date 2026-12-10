import { type ModuleName } from "./modules";
import { useSession } from "./session";
import { IdentityScreen } from "./identity-screen";
import { NativeWallets } from "./native-wallets";
import { Overview } from "./overview";
import { ProductScreen } from "./product-screen";
import { BillingScreen } from "./billing-screen";
import { ServiceGuide } from "./service-guide";
import { NativeCollections, NativePayouts } from "./native-payments";
import { NativeTreasury } from "./native-treasury";
import { NativeRecords } from "./native-records";
import { NativeWebhooks } from "./native-webhooks";
import { NativeCompliance } from "./native-compliance";

import { NativeCrossChain } from "./native-cross-chain";
import { NativeGas } from "./native-gas";

export function RealScreen({ name }: { name: ModuleName }) {
  const { org } = useSession();
  if (org.environment === "staging") {
    if (name === "cross-chain") return <NativeCrossChain key={org.id} />;
    if (name === "gas") return <NativeGas key={org.id} />;
    if (name === "compliance") return <NativeCompliance key={org.id} />;
    if (name === "collections" || name === "checkout")
      return (
        <NativeCollections
          key={`${org.id}:${name}`}
          checkout={name === "checkout"}
        />
      );
    if (name === "payouts") return <NativePayouts key={org.id} />;
    if (name === "treasury") return <NativeTreasury key={org.id} />;
    if (name === "outcomes" || name === "recovery")
      return (
        <NativeRecords
          key={`${org.id}:${name}`}
          recovery={name === "recovery"}
        />
      );
  }
  if (name === "wallets")
    return (
      <>
        <NativeWallets key={org.id} />
        <ServiceGuide service="wallets" />
      </>
    );
  if (name === "billing")
    return (
      <>
        <BillingScreen key={org.id} />
        <ServiceGuide service="billing" />
      </>
    );
  if (name === "developers")
    return (
      <>
        <IdentityScreen key={`${org.id}:${name}`} name={name} />
        {org.environment === "staging" && (
          <NativeWebhooks key={`${org.id}:webhooks`} />
        )}
        <ServiceGuide service="developers" />
      </>
    );
  if (name === "team")
    return <IdentityScreen key={`${org.id}:${name}`} name={name} />;
  if (name === "support")
    return (
      <>
        <h1>Support</h1>
        <section className="panel">
          <h2>Contact Azums</h2>
          <p>
            <a href="mailto:support@getazums.com">support@getazums.com</a>
          </p>
          <p>
            Report security issues to{" "}
            <a href="mailto:security@getazums.com">security@getazums.com</a>.
            Never send signing keys, passwords or recovery codes.
          </p>
        </section>
      </>
    );
  if (name === "overview") return <Overview key={org.id} />;
  return <ProductScreen name={name} />;
}
