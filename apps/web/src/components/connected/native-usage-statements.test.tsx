import { readFileSync } from "node:fs";
import { webcrypto } from "node:crypto";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { NativeUsageStatements } from "./native-usage-statements";
import { PendingRequests } from "@/api/pending";
import type { NativeResponse } from "@/api/native-financial";
const session = vi.hoisted(() => ({ value: {} as Record<string, unknown> }));
vi.mock("./session", () => ({
  useSession: () => session.value,
  ErrorNotice: ({ error }: { error: unknown }) =>
    error ? <div role="alert">Request could not be confirmed.</div> : null,
}));
const file = process.env["AZUMS_NATIVE_FINANCIAL_WIRE_FILE"];
const cctpFile = process.env["AZUMS_NATIVE_CCTP_WIRE_FILE"];
describe.skipIf(!file)("Rust-produced usage statement UI", () => {
  const documents = file ? JSON.parse(readFileSync(file, "utf8")) : {};
  const value = documents[
    "get_v1_organizations_org_native_billing"
  ] as NativeResponse<"get_v1_organizations_org_native_billing">;
  beforeEach(() => {
    vi.stubGlobal("crypto", webcrypto);
    session.value = {
      org: {
        id: value.organization_id,
        permissions: ["billing:read", "billing:write"],
      },
      pending: new PendingRequests(),
    };
  });
  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });
  it("retains the original request after a lost response without automatic mutation retry", async () => {
    const fetch = vi.fn().mockRejectedValue(Error("lost response"));
    vi.stubGlobal("fetch", fetch);
    const refresh = vi.fn().mockResolvedValue(undefined);
    render(<NativeUsageStatements value={value} onRefresh={refresh} />);
    const action = screen.getAllByRole("button", {
      name: "Save statement",
    })[0]!;
    fireEvent.click(action);
    fireEvent.click(action);
    await screen.findByRole("alert");
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(refresh).toHaveBeenCalledTimes(1);
    const first = fetch.mock.calls[0]![1] as RequestInit;
    fireEvent.click(action);
    await waitFor(() => expect(fetch).toHaveBeenCalledTimes(2));
    const second = fetch.mock.calls[1]![1] as RequestInit;
    expect(first.body).toBe(second.body);
    expect(first.headers).toEqual(second.headers);
    expect(JSON.parse(String(first.body))).toMatchObject({
      expected_usage_sha256: value.usage.usage_sha256,
      pricing_version: value.quotes[0]!.pricing_version,
    });
  });
  it("handles a failed reconciliation refresh without resubmitting or exposing provider errors", async () => {
    const fetch = vi.fn().mockRejectedValue(Error("private provider details"));
    vi.stubGlobal("fetch", fetch);
    const refresh = vi.fn().mockRejectedValue(Error("refresh failed"));
    render(<NativeUsageStatements value={value} onRefresh={refresh} />);
    fireEvent.click(
      screen.getAllByRole("button", { name: "Save statement" })[0]!,
    );
    await screen.findByRole("alert");
    await waitFor(() => expect(refresh).toHaveBeenCalledTimes(1));
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(screen.queryByText(/private provider/)).toBeNull();
  });
  it("hides another workspace's statement and write controls from a read-only user", () => {
    session.value = {
      org: { id: value.organization_id, permissions: ["billing:read"] },
      pending: new PendingRequests(),
    };
    const result = render(
      <NativeUsageStatements value={value} onRefresh={vi.fn()} />,
    );
    expect(screen.queryByRole("button", { name: "Save statement" })).toBeNull();
    result.rerender(
      <NativeUsageStatements
        value={{
          ...value,
          organization_id: "00000000-0000-4000-8000-000000000000",
        }}
        onRefresh={vi.fn()}
      />,
    );
    expect(screen.queryByText("Proposed usage statements")).toBeNull();
  });
});

describe.skipIf(!cctpFile)("Rust-produced cross-chain usage charges", () => {
  const wire = cctpFile ? JSON.parse(readFileSync(cctpFile, "utf8")) : {};
  const value =
    wire.billing as NativeResponse<"get_v1_organizations_org_native_billing">;
  afterEach(() => cleanup());
  it("shows the backend surcharge and explains one-parent metering", () => {
    session.value = {
      org: { id: value.organization_id, permissions: ["billing:read"] },
      pending: new PendingRequests(),
    };
    render(<NativeUsageStatements value={value} onRefresh={vi.fn()} />);
    expect(value.usage.completed_operations).toBe(1);
    expect(value.usage.cross_chain_workflows).toBe(1);
    expect(value.quotes[0]!.cctp_total_minor).toBe("35");
    expect(
      screen.getByRole("columnheader", { name: "Cross-chain surcharge" }),
    ).toBeTruthy();
    expect(screen.getAllByText("$0.35").length).toBeGreaterThan(0);
    expect(
      screen.getByText(/Internal approval, burn and mint steps/),
    ).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Save statement" })).toBeNull();
  });
  it("keeps a saved V1 statement at its original total without inventing a surcharge", () => {
    const legacy =
      wire.legacy_response as NativeResponse<"post_v1_organizations_org_native_billing_invoices">;
    session.value = {
      org: { id: legacy.organization_id, permissions: ["billing:read"] },
      pending: new PendingRequests(),
    };
    render(<NativeUsageStatements value={legacy} onRefresh={vi.fn()} />);
    expect(legacy.basis).toBe("native_completed_operations_v1");
    expect(legacy.quotes[0]!.total_minor).toBe("0");
    expect(legacy.quotes[0]!.cctp_total_minor).toBeUndefined();
    expect(screen.getByText("Not reported")).toBeTruthy();
    expect(screen.getAllByText("$0.00").length).toBeGreaterThan(0);
    expect(screen.queryByText("$0.35")).toBeNull();
  });
});
