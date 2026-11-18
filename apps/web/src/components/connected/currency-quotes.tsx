import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { commercial, money } from "@/api/commercial";
import { loadPricing } from "@/api/pricing";
import {
  chargeCurrency,
  currencyCatalog,
  currencyQuote,
} from "@/api/payment-currencies";
import { useSession, ErrorNotice } from "./session";
import type { z } from "zod";

export function CurrencyQuotes() {
  const { org, session, expired } = useSession();
  const [currency, setCurrency] =
    useState<z.infer<typeof chargeCurrency>>("NGN");
  const [plan, setPlan] = useState("launch");
  const [interval, setInterval] = useState("monthly");
  const [quote, setQuote] = useState<z.infer<typeof currencyQuote>>();
  const [error, setError] = useState<unknown>();
  const [busy, setBusy] = useState(false);
  const currencies = useQuery({
    queryKey: [session.user.id, org.environment, org.id, "payment-currencies"],
    queryFn: ({ signal }) =>
      commercial(
        org.id,
        "currencies",
        currencyCatalog,
        undefined,
        undefined,
        signal,
      ),
    retry: false,
  });
  const catalog = useQuery({
    queryKey: ["proposed-pricing"],
    queryFn: ({ signal }) => loadPricing(signal),
    retry: false,
  });
  async function preview() {
    if (!catalog.data) return;
    setBusy(true);
    setError(undefined);
    setQuote(undefined);
    // A reference quote is not an order. Retrying with this identity reads the
    // original price and expiry, including after an uncertain network result.
    const storage = `azums-currency-quote:${session.user.id}:${org.environment}:${org.id}:${catalog.data.version}:${plan}:${interval}:${currency}`;
    let key = sessionStorage.getItem(storage);
    if (!key) {
      key = crypto.randomUUID();
      sessionStorage.setItem(storage, key);
    }
    try {
      const value = await commercial(
        org.id,
        "quotes",
        currencyQuote,
        {
          plan_id: plan,
          interval,
          currency,
          catalog_version: catalog.data.version,
        },
        key,
      );
      setQuote(value);
      if (!value.unexpired) sessionStorage.removeItem(storage);
    } catch (e) {
      setError(e);
      if (e instanceof Error && "status" in e && e.status === 401) expired();
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="panel space-y-4">
      <h2>Payment currencies</h2>
      <p>
        The catalog is priced in USD. A reference conversion lets you review a
        local amount; checkout remains closed until merchant enablement and
        subscription acceptance are verified.
      </p>
      <ErrorNotice error={error ?? currencies.error ?? catalog.error} />
      {currencies.isPending && (
        <p role="status">Loading currency availability…</p>
      )}
      {currencies.data && (
        <>
          <div className="flex flex-wrap gap-2">
            {currencies.data.currencies.map((c) => (
              <span
                key={c.code}
                className="rounded-full border px-3 py-1 text-sm"
              >
                {c.code} · Merchant verification pending
              </span>
            ))}
          </div>
          <p className="text-sm text-muted-foreground">
            {currencies.data.international_cards}
          </p>
        </>
      )}
      {org.permissions.includes("billing:write") && currencies.data && (
        <form
          className="flex flex-wrap items-end gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            void preview();
          }}
        >
          <label>
            Plan
            <select
              className="ml-2 rounded border bg-background px-3 py-2"
              value={plan}
              onChange={(e) => {
                setPlan(e.target.value);
                setQuote(undefined);
              }}
            >
              {catalog.data?.plans
                .filter((p) => ["launch", "growth", "scale"].includes(p.id))
                .map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
            </select>
          </label>
          <label>
            Interval
            <select
              className="ml-2 rounded border bg-background px-3 py-2"
              value={interval}
              onChange={(e) => {
                setInterval(e.target.value);
                setQuote(undefined);
              }}
            >
              <option value="monthly">Monthly</option>
              <option value="annually">Yearly, upfront</option>
            </select>
          </label>
          <label>
            Reference currency
            <select
              className="ml-2 rounded border bg-background px-3 py-2"
              value={currency}
              onChange={(e) => {
                setCurrency(chargeCurrency.parse(e.target.value));
                setQuote(undefined);
              }}
            >
              {currencies.data.currencies.map((c) => (
                <option key={c.code} value={c.code}>
                  {c.code} — {c.name}
                </option>
              ))}
            </select>
          </label>
          <button disabled={busy || !catalog.data}>Preview conversion</button>
        </form>
      )}
      {quote && (
        <div role="status" className="rounded-lg border p-4">
          <p className="text-lg font-semibold">
            {money(quote.catalog_amount_minor, "USD")} →{" "}
            {money(quote.provider_amount_minor, quote.currency)}
          </p>
          <p>
            Reference quote · {quote.unexpired ? "Expires" : "Expired"}{" "}
            {new Date(quote.expires_epoch * 1000).toLocaleString()}
          </p>
          <p>
            No payment or renewal has been authorized. Bank conversion rates may
            differ.
          </p>
          {quote.fx_attribution && (
            <a
              className="underline"
              href={quote.fx_attribution}
              target="_blank"
              rel="noopener noreferrer"
            >
              Rates by ExchangeRate-API
            </a>
          )}
        </div>
      )}
    </section>
  );
}
