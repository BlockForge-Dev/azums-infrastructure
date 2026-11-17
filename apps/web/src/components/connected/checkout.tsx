import { useQuery } from "@tanstack/react-query";
import { call } from "@/api/client";
import { formatUnits } from "@/api/amounts";
import { BrandMark } from "../brand";
import { ErrorNotice } from "./session";
export function PublicCheckout({ token }: { token: string }) {
  const valid = /^[a-f0-9]{64}$/.test(token);
  const query = useQuery({
    queryKey: ["public-checkout", token],
    queryFn: ({ signal }) =>
      call("get_v1_checkout_token", {
        params: { token },
        anonymous: true,
        signal,
      }),
    retry: false,
    gcTime: 0,
    staleTime: 0,
    refetchOnWindowFocus: false,
    enabled: valid,
  });
  const checkout = query.data?.checkout;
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
          <p role="status">Loading checkout…</p>
        ) : query.error ? (
          <>
            <h1>Checkout unavailable</h1>
            <ErrorNotice error={query.error} />
          </>
        ) : (
          checkout && (
            <>
              <h1>{checkout.title}</h1>
              <p>{checkout.merchant.display_name}</p>
              <div className="payer-amount">
                {formatUnits(checkout.amount_raw, checkout.decimals)}{" "}
                <span>{checkout.symbol}</span>
              </div>
              <p>
                {checkout.network_id} · {checkout.asset_id}
              </p>
              <div className="connected-notice">
                Sandbox checkout · Do not send funds
              </div>
              <dl className="record-details">
                <div>
                  <dt>Payment state</dt>
                  <dd data-testid="checkout-state">{checkout.state}</dd>
                </div>
                <div>
                  <dt>Expiry</dt>
                  <dd>
                    {new Date(checkout.expires_at_epoch * 1000).toISOString()}
                  </dd>
                </div>
                <div>
                  <dt>Backend time</dt>
                  <dd>
                    {new Date(checkout.server_now_epoch * 1000).toISOString()}
                  </dd>
                </div>
                <div>
                  <dt>Revision</dt>
                  <dd>{checkout.revision}</dd>
                </div>
                <div>
                  <dt>Projection</dt>
                  <dd>
                    {checkout.projection_stale
                      ? "Stale · Refresh required"
                      : "Current at last backend read"}
                  </dd>
                </div>
                <div>
                  <dt>Receiving address</dt>
                  <dd>Unavailable</dd>
                </div>
                <div>
                  <dt>Actual deposit verified</dt>
                  <dd>No</dd>
                </div>
                <div>
                  <dt>Financial credit created</dt>
                  <dd>No</dd>
                </div>
              </dl>
              <p>
                No payment destination or QR code has been issued. Fixture
                payment states do not prove on-chain settlement.
              </p>
              <details>
                <summary>Backend payment summary</summary>
                <pre>{JSON.stringify(checkout.summary, null, 2)}</pre>
              </details>
              <button
                disabled={query.isFetching}
                onClick={() => void query.refetch()}
              >
                Refresh payment status
              </button>
            </>
          )
        )}
      </section>
      <p className="detail-note">
        Powered by Azums · Customer-controlled infrastructure
      </p>
    </main>
  );
}
