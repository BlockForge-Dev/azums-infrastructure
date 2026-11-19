import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { StaffConsole } from "./console";
const state = vi.hoisted(() => ({
  path: "/internal",
  permissions: ["internal.overview.read", "internal.platform.read"],
}));
vi.mock("@tanstack/react-router", () => ({
  useLocation: ({ select }: { select: (l: { pathname: string }) => string }) =>
    select({ pathname: state.path }),
}));
vi.mock("@/api/staff", async (original) => ({
  ...(await original<typeof import("@/api/staff")>()),
  staffRequest: vi.fn(async (path: string) => {
    if (path === "session")
      return {
        staff_id: "staff",
        name: "Test staff",
        email: "staff@example.test",
        role: "read_only_admin",
        permissions: state.permissions,
        mfa_verified: true,
        environment: "staging",
        expires_epoch: Math.floor(Date.now() / 1000) + 1800,
      };
    if (path === "overview")
      return {
        organizations: 2,
        users: 2,
        wallets: 0,
        verified_test_payment_receipts: 1,
        environment: "staging",
        financial_execution_enabled: false,
        administrative_writes_enabled: false,
      };
    if (path === "integrations")
      return {
        environment: "staging",
        generated_at_epoch: 1,
        real_money_enabled: false,
        providers: [],
        modules: [],
      };
    if (path === "sections/billing")
      return {
        section: "billing",
        title: "Billing & Revenue",
        description: "Verified receipts",
        environment: "staging",
        data_state: "available",
        columns: [
          { key: "id", label: "Receipt", kind: "text" },
          { key: "amount", label: "Amount", kind: "money" },
          { key: "currency", label: "Currency", kind: "text" },
        ],
        rows: [{ id: "original", amount: "13392111", currency: "NGN" }],
        total_count: 1,
        limit: 50,
        note: "Verified records",
        administrative_writes_enabled: false,
        financial_execution_enabled: false,
      };
    throw Error("Unexpected test operation");
  }),
}));
beforeEach(() => {
  state.path = "/internal";
  state.permissions = ["internal.overview.read", "internal.platform.read"];
});
afterEach(cleanup);
it("opens all thirteen admin sections through links instead of disabled navigation", async () => {
  render(<StaffConsole />);
  await screen.findByText("Welcome, Test staff");
  const nav = screen.getByRole("navigation", { name: "Command Center" });
  const links = within(nav).getAllByRole("link");
  expect(links).toHaveLength(13);
  expect(within(nav).queryAllByRole("button")).toHaveLength(0);
  for (const link of links) {
    expect(link.getAttribute("href")).toMatch(/^\/internal/);
    expect(link.getAttribute("aria-disabled")).not.toBe("true");
  }
});
it("renders the selected admin page and genuine-shaped financial records rather than the overview fallback", async () => {
  state.path = "/internal/billing";
  render(<StaffConsole />);
  await screen.findByText("Verified receipts");
  expect(screen.getByText("NGN 133,921.11")).toBeTruthy();
  expect(screen.queryByText("This section is not connected")).toBeNull();
  expect(
    screen
      .getByRole("link", { name: "Billing & Revenue" })
      .getAttribute("aria-current"),
  ).toBe("page");
});
it("keeps navigation viewable while refusing detailed records without a platform-read grant", async () => {
  state.path = "/internal/billing";
  state.permissions = ["internal.overview.read"];
  render(<StaffConsole />);
  await screen.findByText(
    "Detailed records require an explicit platform-read staff grant.",
  );
  expect(screen.queryByText("NGN 133,921.11")).toBeNull();
  expect(
    within(
      screen.getByRole("navigation", { name: "Command Center" }),
    ).getAllByRole("link"),
  ).toHaveLength(13);
});
