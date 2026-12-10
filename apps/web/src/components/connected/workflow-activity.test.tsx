import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, expect, it, vi } from "vitest";
import { WorkflowActivity } from "./workflow-activity";
const context = vi.hoisted(() => ({
  org: {
    id: "11111111-1111-4111-8111-111111111111",
    environment: "staging",
    permissions: ["organization:read", "billing:read"],
  },
  session: { user: { id: "customer-a" } },
}));
vi.mock("./session", () => ({
  useSession: () => context,
  ErrorNotice: ({ error }: { error: unknown }) =>
    error ? <p role="alert">Activity is unavailable</p> : null,
}));
import * as api from "@/api/workflows";
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  context.org.permissions = ["organization:read", "billing:read"];
});
const operation: api.WorkflowOperation = {
  id: "22222222-2222-4222-8222-222222222222",
  kind: "subscription_payment",
  service: "billing",
  phase: "verified",
  source_status: "paid",
  recorded_at: "2026-11-20T00:00:00Z",
  time_basis: "original_record",
  amount: {
    raw: "9007199254740993",
    unit: "NGN",
    decimals: 2,
    kind: "provider_minor",
  },
  receipt_id: "33333333-3333-4333-8333-333333333333",
  parent_payment_id: null,
  attention_required: false,
  source_href: "/app/billing",
  stablecoin_settlement_asserted: false,
  customer_ledger_credit_asserted: false,
  read_only: true,
};
const page = {
  organization_id: context.org.id,
  environment: "staging" as const,
  operations: [operation],
  next_cursor: "next_page" as string | null,
  visibility: "current_actor_and_scopes" as const,
  source_time_boundary_epoch: 1,
  states_are_current_not_a_historical_snapshot: true as const,
  financial_mutations_performed: false as const,
  read_only: true as const,
};
function prepare() {
  vi.spyOn(api, "loadReliability").mockResolvedValue({
    organization_id: context.org.id,
    environment: "staging",
    observed_at_epoch: 1,
    visibility: "current_actor_and_scopes",
    counts: {
      visible_operations: 1,
      unresolved_operations: 0,
      verified_subscription_payments: 1,
    },
    wallet_records_visible: false,
    billing_records_visible: true,
    metrics: [],
    production_sla_proven: false,
    read_only: true,
  });
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  const view = (
    <QueryClientProvider client={client}>
      <WorkflowActivity />
    </QueryClientProvider>
  );
  return { view, client };
}
it("shows exact billing amounts, reads the next cursor and resets on a scope change", async () => {
  const load = vi
    .spyOn(api, "loadWorkflows")
    .mockImplementation(async (_, cursor) =>
      cursor ? { ...page, operations: [], next_cursor: null } : page,
    );
  const { view, client } = prepare();
  const rendered = render(view);
  expect(await screen.findByText("90071992547409.93 NGN")).toBeTruthy();
  expect(screen.queryByText(/ledger credit/i)).toBeNull();
  fireEvent.click(screen.getByText("Next"));
  await screen.findByText("Your activity starts here");
  expect(load).toHaveBeenCalledWith(
    context.org,
    "next_page",
    expect.any(AbortSignal),
  );
  context.org = { ...context.org, permissions: ["organization:read"] };
  rendered.rerender(
    <QueryClientProvider client={client}>
      <WorkflowActivity />
    </QueryClientProvider>,
  );
  await waitFor(() =>
    expect(load).toHaveBeenLastCalledWith(
      context.org,
      undefined,
      expect.any(AbortSignal),
    ),
  );
  client.clear();
});
it("shows a failed read without turning it into an empty successful activity list", async () => {
  vi.spyOn(api, "loadWorkflows").mockRejectedValue(
    new Error("private diagnostic"),
  );
  const { view, client } = prepare();
  render(view);
  await screen.findByRole("alert");
  expect(screen.queryByText("Your activity starts here")).toBeNull();
  expect(screen.queryByText("private diagnostic")).toBeNull();
  client.clear();
});
