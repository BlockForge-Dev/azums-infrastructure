import { useRef, useState } from "react";
import { NativeCrossChainCreate } from "./native-cross-chain-create";
import {
  nativeWalletApi,
  walletList,
  walletAssertion,
} from "@/api/native-wallets";
import {
  browserWalletScope,
  signBrowserWalletRequest,
} from "./browser-wallet-helpers";
import { NativeOutcomeAction } from "./native-outcomes";
import { useQuery } from "@tanstack/react-query";
import {
  ArrowLeftRight,
  CheckCircle2,
  Clock3,
  RefreshCw,
  Search,
  TriangleAlert,
} from "lucide-react";
import { nativeCall } from "@/api/native-financial";
import { formatUnits } from "@/api/amounts";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  EmptyState,
  MetricCard,
  NetworkIcon,
  PageHeader,
} from "./design-primitives";
import { useSession, ErrorNotice } from "./session";
import type { NativeResponse } from "@/api/native-financial";

type Workflow =
  NativeResponse<"get_v1_organizations_org_native_cross-chain">["workflows"][number];
const labels: Record<Workflow["stage"], string> = {
  completed: "Completed",
  closed_before_burn: "Closed before burn",
  source_failed: "Source failed",
  destination_failed: "Destination failed",
  destination_signing_unknown: "Destination approval needs review",
  destination_unknown: "Confirming destination",
  destination_signed: "Destination approved",
  awaiting_destination_signature: "Awaiting destination approval",
  awaiting_attestation: "Awaiting attestation",
  awaiting_destination: "Ready for destination approval",
  attestation_review: "Attestation needs review",
  source_signing_unknown: "Source approval needs review",
  source_unknown: "Confirming source",
  source_signed: "Source approved",
  awaiting_source_signature: "Awaiting source approval",
  awaiting_source: "Awaiting source",
};
const networkLabel = (network: Workflow["source_network"]) =>
  network === "base_sepolia" ? "Base Sepolia" : "Solana Devnet";

export function NativeCrossChain() {
  const { org, session, pending } = useSession();
  const [search, setSearch] = useState("");
  const [selectedId, setSelectedId] = useState<string>();
  const actionLock = useRef(false);
  const [busy, setBusy] = useState(false);
  const [actionError, setActionError] = useState<unknown>();
  const canRead = org.permissions.includes("payouts:read");
  const query = useQuery({
    queryKey: [
      session.user.id,
      org.environment,
      org.id,
      [...org.permissions].sort().join(","),
      "native-cross-chain",
    ],
    enabled: canRead && org.environment === "staging",
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_cross-chain",
        { org: org.id },
        { signal },
      ),
    retry: false,
    refetchInterval: 30000,
  });
  // An expired/revoked session must not leave its earlier financial snapshot visible.
  const data =
    !query.error && canRead && query.data?.environment === org.environment
      ? query.data
      : undefined;
  const rows =
    data?.workflows.filter((w) =>
      `${w.merchant_reference} ${labels[w.stage]} ${networkLabel(w.source_network)} ${networkLabel(w.destination_network)}`
        .toLowerCase()
        .includes(search.toLowerCase()),
    ) ?? [];
  const selected = data?.workflows.find((w) => w.id === selectedId);
  const metrics = [
    {
      label: "Bridged volume",
      value: data
        ? `${formatUnits(data.summary.completed_net_raw, 6)} USDC`
        : "—",
      icon: <ArrowLeftRight size={16} />,
      footnote: "Completed net USDC received",
    },
    {
      label: "In transit",
      value: data ? String(data.summary.in_transit) : "—",
      icon: <Clock3 size={16} />,
      footnote: "Burned and awaiting destination completion",
    },
    {
      label: "Transfers",
      value: data ? String(data.summary.total_count) : "—",
      icon: <CheckCircle2 size={16} />,
      footnote: "All recorded transfers",
    },
    {
      label: "Needs review",
      value: data ? String(data.summary.needs_review) : "—",
      icon: <TriangleAlert size={16} />,
      footnote: "Fee or uncertain transaction review",
    },
  ];

  async function customerApproval(
    request: {
      authorization_method?: string;
      browser_public_key?: string | null;
      original_body: string;
      credential_id: string;
      rp_id: string;
    },
    walletId: string,
  ) {
    if (request.authorization_method !== "browser_key")
      return walletAssertion(
        request.original_body,
        request.credential_id,
        request.rp_id,
      );
    const list = await nativeWalletApi(org.id, "wallets", walletList);
    const wallet = list.wallets.find((w) => w.id === walletId);
    if (
      !wallet ||
      wallet.authorization_method !== "browser_key" ||
      !wallet.ownership_verified ||
      wallet.state !== "connected" ||
      wallet.browser_public_key !== request.browser_public_key
    )
      throw Error(
        "Refresh and verify your original browser wallet before signing.",
      );
    return signBrowserWalletRequest(
      browserWalletScope(session.user.id, org.id, wallet.enrollment_id),
      request.original_body,
      wallet.browser_public_key!,
      request.credential_id,
    );
  }

  async function act(
    workflow: Workflow,
    action:
      | "sign"
      | "signing"
      | "reconcile"
      | "cancel"
      | "dispatch"
      | "attestation"
      | "attestation-retry"
      | "prepare-destination"
      | "destination-sign"
      | "destination-signing"
      | "destination-reconcile"
      | "destination-dispatch"
      | "destination-fees",
  ) {
    if (actionLock.current) return;
    actionLock.current = true;
    setBusy(true);
    setActionError(undefined);
    const params = { org: org.id, id: workflow.id };
    try {
      if (action === "prepare-destination") {
        const body = {};
        const fingerprint = await pending.fingerprint(
          org.id,
          "prepare-native-cctp-mint",
          { parent: workflow.id, previous: workflow.destination_transfer_id },
          body,
        );
        const key = pending.original(fingerprint) ?? crypto.randomUUID();
        pending.retain(fingerprint, key);
        await nativeCall(
          "post_v1_organizations_org_native_cross-chain_id_destination",
          params,
          { body, key },
        );
      } else if (action === "destination-sign") {
        const request = await nativeCall(
          "get_v1_organizations_org_native_cross-chain_id_destination_signing-request",
          params,
        );
        if (
          request.id !== workflow.destination_transfer_id ||
          request.intent["network"] !== workflow.destination_network ||
          workflow.attested_net_amount_raw === null ||
          request.intent["amount_raw"] !== workflow.attested_net_amount_raw ||
          request.intent["gross_amount_raw"] !== workflow.amount_raw ||
          request.intent["max_protocol_fee_raw"] !==
            workflow.max_protocol_fee_raw
        )
          throw Error(
            "The original destination changed. Refresh and review it again.",
          );
        const body = await customerApproval(
          request,
          workflow.destination_wallet_id,
        );
        await nativeCall(
          "post_v1_organizations_org_native_cross-chain_id_destination_sign",
          params,
          { body },
        );
      } else if (action === "destination-signing")
        await nativeCall(
          "post_v1_organizations_org_native_cross-chain_id_destination_signing-reconcile",
          params,
          { body: {} },
        );
      else if (action === "destination-reconcile")
        await nativeCall(
          "post_v1_organizations_org_native_cross-chain_id_destination_reconcile",
          params,
          { body: {} },
        );
      else if (action === "destination-dispatch")
        await nativeCall(
          "post_v1_organizations_org_native_cross-chain_id_destination_dispatch",
          params,
          { body: {} },
        );
      else if (action === "destination-fees")
        await nativeCall(
          "post_v1_organizations_org_native_cross-chain_id_destination_fees",
          params,
          { body: {} },
        );
      else if (action === "sign") {
        const request = await nativeCall(
          "get_v1_organizations_org_native_cross-chain_id_source_signing-request",
          params,
        );
        if (
          request.id !== workflow.source_transfer_id ||
          request.intent["network"] !== workflow.source_network ||
          request.intent["amount_raw"] !== workflow.amount_raw ||
          request.intent["max_protocol_fee_raw"] !==
            workflow.max_protocol_fee_raw
        )
          throw Error(
            "The original transfer changed. Refresh and review it again.",
          );
        const body = await customerApproval(request, workflow.source_wallet_id);
        await nativeCall(
          "post_v1_organizations_org_native_cross-chain_id_source_sign",
          params,
          { body },
        );
      } else if (action === "attestation")
        await nativeCall(
          "post_v1_organizations_org_native_cross-chain_id_attestation",
          params,
          { body: {} },
        );
      else if (action === "attestation-retry")
        await nativeCall(
          "post_v1_organizations_org_native_cross-chain_id_attestation_retry",
          params,
          { body: {} },
        );
      else if (action === "dispatch")
        await nativeCall(
          "post_v1_organizations_org_native_cross-chain_id_source_dispatch",
          params,
          { body: {} },
        );
      else if (action === "cancel")
        await nativeCall(
          "post_v1_organizations_org_native_cross-chain_id_cancel",
          params,
          { body: {} },
        );
      else if (action === "signing")
        await nativeCall(
          "post_v1_organizations_org_native_cross-chain_id_source_signing-reconcile",
          params,
          { body: {} },
        );
      else
        await nativeCall(
          "post_v1_organizations_org_native_cross-chain_id_source_reconcile",
          params,
          { body: {} },
        );
    } catch (cause) {
      setActionError(cause);
    } finally {
      try {
        await query.refetch();
      } finally {
        actionLock.current = false;
        setBusy(false);
      }
    }
  }
  return (
    <div className="space-y-6">
      <PageHeader
        eyebrow="CCTP · NATIVE USDC"
        title="Cross-chain"
        description="Move USDC between Solana and Base and follow each transfer from burn to mint."
        actions={
          <>
            {query.data?.creation_available &&
              org.permissions.includes("payouts:write") &&
              org.permissions.includes("wallets:read") && (
                <NativeCrossChainCreate
                  refresh={() => query.refetch().then(() => undefined)}
                />
              )}
            <Button
              variant="outline"
              disabled={!canRead || query.isFetching}
              onClick={() => void query.refetch()}
            >
              <RefreshCw size={16} />
              Refresh
            </Button>
          </>
        }
      />
      <ErrorNotice error={query.error ?? actionError} />
      {!canRead && (
        <p role="status">You need transfer access to view this page.</p>
      )}
      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        {metrics.map((m) => (
          <MetricCard key={m.label} {...m} />
        ))}
      </div>
      <section>
        <div className="section-heading">
          <h2>Transfers</h2>
          <div className="search-field">
            <Search size={14} />
            <input
              aria-label="Search transfers"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search transfers…"
            />
          </div>
        </div>
        <div className="panel">
          <div className="filter-bar design-filter">
            <span>All transfers</span>
            <span>
              Latest 100 records · {data?.summary.total_count ?? "—"} total
            </span>
          </div>
          {canRead && query.isPending ? (
            <p role="status">Loading transfers…</p>
          ) : data && !data.workflows.length ? (
            <EmptyState
              icon={<ArrowLeftRight size={26} />}
              title="From one network to the next"
              description="Your transfers will appear here as they progress from source burn to destination mint."
            />
          ) : data ? (
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Transfer</th>
                    <th>Amount</th>
                    <th>Route</th>
                    <th>Status</th>
                    <th>Started</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((w) => (
                    <tr key={w.id}>
                      <td>
                        <button
                          className="text-primary hover:underline"
                          onClick={() => setSelectedId(w.id)}
                        >
                          {w.merchant_reference}
                        </button>
                      </td>
                      <td className="font-mono">
                        {formatUnits(w.amount_raw, w.decimals)} USDC
                      </td>
                      <td>
                        <span className="inline-flex items-center gap-2">
                          <NetworkIcon network={w.source_network} small />
                          {networkLabel(w.source_network)} →{" "}
                          <NetworkIcon network={w.destination_network} small />
                          {networkLabel(w.destination_network)}
                        </span>
                      </td>
                      <td>
                        {labels[w.stage]}
                        {w.fee_review && (
                          <span className="block text-sm text-amber-600">
                            Fees under review
                          </span>
                        )}
                      </td>
                      <td>{new Date(w.created_at).toLocaleString()}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
              {!rows.length && (
                <p role="status">No transfers match your search.</p>
              )}
            </div>
          ) : null}
        </div>
      </section>
      <Dialog
        open={Boolean(selected)}
        onOpenChange={(open) => {
          if (!open) setSelectedId(undefined);
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{selected?.merchant_reference}</DialogTitle>
            <DialogDescription>
              Track the original transfer and its network fees.
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={actionError} />
          {selected && (
            <dl className="grid gap-3 text-sm">
              {org.permissions.includes("outcomes:read") && (
                <div>
                  <NativeOutcomeAction kind="cross_chain" id={selected.id} />
                </div>
              )}
              <div>
                <dt>Status</dt>
                <dd>{labels[selected.stage]}</dd>
              </div>

              <div>
                <dt>Minimum to receive</dt>
                <dd>
                  At least
                  {formatUnits(
                    (
                      BigInt(selected.amount_raw) -
                      BigInt(selected.max_protocol_fee_raw)
                    ).toString(),
                    6,
                  )}{" "}
                  USDC
                </dd>
              </div>
              <div>
                <dt>Maximum protocol fee</dt>
                <dd>{formatUnits(selected.max_protocol_fee_raw, 6)} USDC</dd>
              </div>
              <div>
                <dt>Source fee budget held</dt>
                <dd>
                  {formatUnits(
                    selected.source_fee_held_raw,
                    selected.source_network === "solana_devnet" ? 9 : 18,
                  )}{" "}
                  {selected.source_network === "solana_devnet" ? "SOL" : "ETH"}
                </dd>
              </div>
              <div>
                <dt>Destination fee budget held</dt>
                <dd>
                  {formatUnits(
                    selected.destination_fee_held_raw,
                    selected.destination_network === "solana_devnet" ? 9 : 18,
                  )}{" "}
                  {selected.destination_network === "solana_devnet"
                    ? "SOL"
                    : "ETH"}
                </dd>
              </div>
              {org.permissions.includes("payouts:write") && (
                <div className="flex flex-wrap gap-2">
                  {selected.stage === "awaiting_source_signature" &&
                    org.permissions.includes("payouts:approve") && (
                      <Button
                        disabled={busy}
                        onClick={() => void act(selected, "sign")}
                      >
                        Approve original burn with passkey
                      </Button>
                    )}
                  {selected.stage === "source_signed" &&
                    query.data?.execution_available &&
                    org.permissions.includes("payouts:approve") && (
                      <Button
                        disabled={busy}
                        onClick={() => void act(selected, "dispatch")}
                      >
                        Submit original burn
                      </Button>
                    )}
                  {selected.stage === "awaiting_attestation" && (
                    <Button
                      disabled={busy}
                      onClick={() => void act(selected, "attestation")}
                    >
                      Check attestation
                    </Button>
                  )}
                  {selected.stage === "attestation_review" && (
                    <Button
                      disabled={busy}
                      onClick={() => void act(selected, "attestation-retry")}
                    >
                      Resume attestation checks
                    </Button>
                  )}
                  {selected.stage === "awaiting_attestation" && (
                    <Button
                      disabled={busy}
                      onClick={() => void act(selected, "attestation")}
                    >
                      Check network attestation
                    </Button>
                  )}
                  {selected.stage === "attestation_review" && (
                    <Button
                      disabled={busy}
                      onClick={() => void act(selected, "attestation-retry")}
                    >
                      Resume network checks
                    </Button>
                  )}
                  {["awaiting_destination", "destination_failed"].includes(
                    selected.stage,
                  ) && (
                    <Button
                      disabled={busy}
                      onClick={() => void act(selected, "prepare-destination")}
                    >
                      Prepare destination mint
                    </Button>
                  )}
                  {selected.stage === "awaiting_destination_signature" &&
                    org.permissions.includes("payouts:approve") && (
                      <Button
                        disabled={busy}
                        onClick={() => void act(selected, "destination-sign")}
                      >
                        Approve original mint with passkey
                      </Button>
                    )}
                  {selected.stage === "destination_signing_unknown" && (
                    <Button
                      disabled={busy}
                      onClick={() => void act(selected, "destination-signing")}
                    >
                      Check original mint approval
                    </Button>
                  )}
                  {["destination_signed", "destination_unknown"].includes(
                    selected.stage,
                  ) && (
                    <Button
                      disabled={busy}
                      onClick={() =>
                        void act(selected, "destination-reconcile")
                      }
                    >
                      Check original mint result
                    </Button>
                  )}
                  {selected.stage === "destination_signed" &&
                    query.data?.execution_available &&
                    org.permissions.includes("payouts:approve") && (
                      <Button
                        disabled={busy}
                        onClick={() =>
                          void act(selected, "destination-dispatch")
                        }
                      >
                        Submit original mint
                      </Button>
                    )}
                  {selected.stage === "destination_failed" && (
                    <Button
                      disabled={busy}
                      onClick={() => void act(selected, "destination-fees")}
                    >
                      Reconcile original mint fees
                    </Button>
                  )}
                  {selected.stage === "source_signing_unknown" && (
                    <Button
                      disabled={busy}
                      onClick={() => void act(selected, "signing")}
                    >
                      Check original approval
                    </Button>
                  )}
                  {["source_signed", "source_unknown"].includes(
                    selected.stage,
                  ) && (
                    <Button
                      disabled={busy}
                      onClick={() => void act(selected, "reconcile")}
                    >
                      Check original result
                    </Button>
                  )}
                  {["awaiting_source", "awaiting_source_signature"].includes(
                    selected.stage,
                  ) && (
                    <Button
                      variant="outline"
                      disabled={busy}
                      onClick={() => void act(selected, "cancel")}
                    >
                      Cancel unsigned transfer
                    </Button>
                  )}
                </div>
              )}
              <div>
                <dt>Network attestation</dt>
                <dd>
                  {selected.attestation_status === "verified"
                    ? "Ready for destination review"
                    : selected.attestation_status === "review"
                      ? "Network checks need review"
                      : selected.attestation_status === "pending"
                        ? "Awaiting the network"
                        : "Awaiting source confirmation"}
                </dd>
              </div>
              <div>
                <dt>Sent</dt>
                <dd>{formatUnits(selected.amount_raw, 6)} USDC</dd>
              </div>
              <div>
                <dt>Received</dt>
                <dd>
                  {selected.net_amount_raw === null
                    ? "Awaiting destination completion"
                    : `${formatUnits(selected.net_amount_raw, 6)} USDC`}
                </dd>
              </div>
              {selected.attested_net_amount_raw !== null && (
                <div>
                  <dt>Attested destination amount</dt>
                  <dd>
                    {formatUnits(selected.attested_net_amount_raw, 6)} USDC
                    {selected.net_amount_raw === null &&
                      " · Awaiting verified mint completion"}
                  </dd>
                </div>
              )}
              <div>
                <dt>Protocol fee</dt>
                <dd>
                  {selected.protocol_fee_raw === null
                    ? "Not finalized"
                    : `${formatUnits(selected.protocol_fee_raw, 6)} USDC`}
                </dd>
              </div>
              <div>
                <dt>Source transaction</dt>
                <dd className="break-all font-mono">
                  {selected.source_transaction_id ?? "Not submitted"}
                </dd>
              </div>
              <div>
                <dt>Destination transaction</dt>
                <dd className="break-all font-mono">
                  {selected.destination_transaction_id ?? "Not submitted"}
                </dd>
              </div>
              <div>
                <dt>Source recovery</dt>
                <dd>
                  {selected.source_recovery_status === "ready"
                    ? "Original burn evidence retained"
                    : selected.source_recovery_status === "review"
                      ? "Evidence needs review"
                      : "Awaiting source evidence"}
                </dd>
              </div>
              {selected.fee_review && (
                <p>
                  Network fees need review. The completed payment status remains
                  recorded separately.
                </p>
              )}
            </dl>
          )}
        </DialogContent>
      </Dialog>
    </div>
  );
}
