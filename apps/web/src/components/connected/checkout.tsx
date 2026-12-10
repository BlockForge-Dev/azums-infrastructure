import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import QRCode from "qrcode";
import { nativeCall } from "@/api/native-financial";
import { formatUnits } from "@/api/amounts";
import { Button } from "@/components/ui/button";
import { BrandMark } from "../brand";
import { ErrorNotice } from "./session";
export function PublicCheckout({ token }: { token: string }) {
  const valid = /^[a-f0-9]{64}$/.test(token);
  const query = useQuery({
    queryKey: ["native-public-checkout", token],
    queryFn: ({ signal }) =>
      nativeCall("get_v1_native_checkout_token", { token }, { signal }),
    retry: false,
    gcTime: 0,
    staleTime: 0,
    refetchOnWindowFocus: false,
    refetchInterval: 10000,
    enabled: valid,
  });
  const checkout = query.data;
  const [qr, setQr] = useState<string>();
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    let active = true;
    setQr(undefined);
    if (checkout?.qr_payload && !query.error)
      void QRCode.toDataURL(checkout.qr_payload, {
        width: 240,
        margin: 2,
        errorCorrectionLevel: "M",
      })
        .then((value) => {
          if (active) setQr(value);
        })
        .catch(() => {});
    return () => {
      active = false;
    };
  }, [checkout?.qr_payload, query.error]);
  // Only a server observation determines payment status, never a browser timer.
  const payable =
    checkout &&
    !query.error &&
    ["awaiting_payment", "partially_paid"].includes(checkout.state) &&
    checkout.server_now_epoch <= checkout.expires_at_epoch &&
    !checkout.review_required;
  return (
    <main className="payer-page">
      <a href="/site" className="brand">
        <BrandMark />
        azums
      </a>
      <section className="payer-card">
        <div className="eyebrow">Merchant checkout</div>
        {!valid ? (
          <h1>Link unavailable</h1>
        ) : query.isPending ? (
          <p role="status">Loading checkout...</p>
        ) : query.error ? (
          <>
            <h1>Checkout unavailable</h1>
            <ErrorNotice error={query.error} />
          </>
        ) : (
          checkout && (
            <>
              <h1>{checkout.title}</h1>
              <p>{checkout.merchant_name}</p>
              <div className="payer-amount">
                {formatUnits(checkout.amount_raw, 6)}{" "}
                <span>{checkout.asset}</span>
              </div>
              <p>
                {checkout.network === "base_sepolia"
                  ? "Base Sepolia"
                  : "Solana Devnet"}
              </p>
              <div className="connected-notice">
                Testnet {checkout.asset} only. Do not send mainnet assets.
              </div>
              <dl className="record-details">
                <div>
                  <dt>Payment status</dt>
                  <dd data-testid="checkout-state">
                    {checkout.state.replaceAll("_", " ")}
                  </dd>
                </div>
                <div>
                  <dt>Received before expiry</dt>
                  <dd>
                    {formatUnits(checkout.finalized_on_time_raw, 6)}{" "}
                    {checkout.asset}
                  </dd>
                </div>
                <div>
                  <dt>Remaining</dt>
                  <dd>
                    {formatUnits(checkout.remaining_raw, 6)} {checkout.asset}
                  </dd>
                </div>
                <div>
                  <dt>Expires</dt>
                  <dd>
                    {new Date(
                      checkout.expires_at_epoch * 1000,
                    ).toLocaleString()}
                  </dd>
                </div>
              </dl>
              {checkout.monitoring_status !== "observed" && (
                <p role="status">
                  Payment monitoring is being updated. Refresh before sending.
                </p>
              )}
              {payable ? (
                <>
                  {checkout.qr_kind === "checkout_link" && (
                    <p>Scan to open this checkout on another device.</p>
                  )}
                  {checkout.qr_kind === "solana_pay_transaction" && (
                    <p>Scan with a Solana Pay wallet set to Solana Devnet.</p>
                  )}
                  {qr && (
                    <img
                      src={qr}
                      width={240}
                      height={240}
                      alt={
                        checkout.qr_kind === "checkout_link"
                          ? "QR code to open this checkout on another device"
                          : checkout.qr_kind === "solana_pay_transaction"
                            ? `Solana Pay transaction request for Solana Devnet ${checkout.asset}`
                            : `QR code for the backend-issued testnet ${checkout.asset} receiving address`
                      }
                    />
                  )}
                  {checkout.qr_kind === "solana_pay_transaction" &&
                    checkout.qr_payload ===
                      `solana:https://staging.getazums.com/v1/native-checkout/${token}/solana-pay` && (
                      <a href={checkout.qr_payload}>Open Solana Pay wallet</a>
                    )}
                  <p>
                    {checkout.network === "solana_devnet"
                      ? `Receiving ${checkout.asset} token account`
                      : "Receiving address"}
                  </p>
                  {checkout.network === "solana_devnet" && (
                    <p>
                      Use a transfer that accepts an existing token-account
                      destination. Do not use this token account as a wallet
                      owner address. The Solana Pay request prepares a transfer
                      to this exact token account for your wallet to review.
                    </p>
                  )}
                  <code className="break-all">
                    {checkout.receiving_address}
                  </code>
                  <Button
                    variant="outline"
                    onClick={() =>
                      void navigator.clipboard
                        .writeText(checkout.receiving_address)
                        .then(() => setCopied(true))
                        .catch(() => setCopied(false))
                    }
                  >
                    {copied ? "Copied" : "Copy address"}
                  </Button>
                  <p>
                    Send exactly {formatUnits(checkout.remaining_raw, 6)}{" "}
                    {checkout.asset}
                    on the network above. This destination is assigned only to
                    this order.
                  </p>
                </>
              ) : (
                <p>
                  {checkout.review_required
                    ? "This payment needs review. Please contact the merchant."
                    : ["paid", "overpaid"].includes(checkout.state)
                      ? "Payment received. The merchant will confirm your order separately."
                      : "This checkout is closed. Contact the merchant before making a payment."}
                </p>
              )}
              <p className="detail-note">
                Status comes from finalized network observations. Merchant
                fulfillment is confirmed separately.
              </p>
            </>
          )
        )}
        <Button
          variant="outline"
          disabled={!valid || query.isFetching}
          onClick={() => void query.refetch()}
        >
          Refresh payment status
        </Button>
      </section>
      <p className="detail-note">
        Powered by Azums - Customer-controlled infrastructure
      </p>
    </main>
  );
}
