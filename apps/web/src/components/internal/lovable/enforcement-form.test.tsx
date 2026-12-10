import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { EnforcementForm } from "./enforcement-form";
import { CCContext, type CCState } from "./state";
const mocks = vi.hoisted(() => ({
  load: vi.fn(),
  change: vi.fn(),
  refresh: vi.fn(),
}));
vi.mock("@/api/staff-restrictions", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/api/staff-restrictions")>()),
  loadRestriction: mocks.load,
  changeRestriction: mocks.change,
}));
vi.mock("./data", () => ({ useRecords: () => ({ refresh: mocks.refresh }) }));
const org = "11111111-1111-4111-8111-111111111111";
const view = {
  organization_id: org,
  state: "active",
  revision: 0,
  can_write: true,
};
function show(canRestrict = true) {
  return render(
    <CCContext.Provider
      value={
        {
          env: "staging",
          range: "24h",
          setRange: vi.fn(),
          network: "all",
          setNetwork: vi.fn(),
          orgId: null,
          openOrg: vi.fn(),
          section: "enforcement",
          canRestrict,
        } satisfies CCState
      }
    >
      <EnforcementForm
        orgId={org}
        orgOptions={[{ id: org, name: "QA Company" }]}
      />
    </CCContext.Provider>,
  );
}
beforeEach(() => {
  mocks.load.mockReset().mockResolvedValue(view);
  mocks.change.mockReset();
  mocks.refresh.mockReset();
});
afterEach(cleanup);
it("preserves read access without enabling a privileged change", async () => {
  show(false);
  await screen.findByText("Your account has read access.");
  await waitFor(() => expect(mocks.load).toHaveBeenCalled());
  expect(
    (screen.getByText("Review action") as HTMLButtonElement).disabled,
  ).toBe(true);
  expect(mocks.change).not.toHaveBeenCalled();
});
it("requires exact confirmation, prevents double click and retains the same intent after lost connectivity", async () => {
  show();
  await waitFor(() =>
    expect(
      (screen.getByText("Review action") as HTMLButtonElement).disabled,
    ).toBe(false),
  );
  fireEvent.change(screen.getByLabelText("Reason"), {
    target: { value: "Documented local review for this organization" },
  });
  fireEvent.change(screen.getByLabelText("Case reference"), {
    target: { value: "CASE-123456" },
  });
  fireEvent.click(screen.getByText("Review action"));
  const confirm = await screen.findByLabelText(
    "Type the organization reference to confirm",
  );
  expect(mocks.change).not.toHaveBeenCalled();
  expect(
    (screen.getByText("Confirm change") as HTMLButtonElement).disabled,
  ).toBe(true);
  fireEvent.change(confirm, { target: { value: org } });
  let reject!: (e: Error) => void;
  mocks.change.mockReturnValueOnce(
    new Promise((_, r) => {
      reject = r;
    }),
  );
  fireEvent.click(screen.getByText("Confirm change"));
  fireEvent.click(screen.getByText("Confirm change"));
  expect(mocks.change).toHaveBeenCalledTimes(1);
  reject(new TypeError("connection lost"));
  await waitFor(() =>
    expect(
      (screen.getByText("Confirm change") as HTMLButtonElement).disabled,
    ).toBe(false),
  );
  expect(screen.queryByText(/Organization status updated/)).toBeNull();
  const original = mocks.change.mock.calls[0];
  mocks.change.mockResolvedValueOnce({ id: "accepted-reference" });
  fireEvent.click(screen.getByText("Confirm change"));
  await screen.findByText(
    "Organization status updated. Reference: accepted-reference",
  );
  expect(mocks.change.mock.calls[1]).toEqual(original);
  expect(mocks.refresh).toHaveBeenCalledTimes(1);
});
it("keeps an accepted result truthful when the follow-up status refresh fails", async () => {
  mocks.load
    .mockResolvedValueOnce(view)
    .mockResolvedValueOnce(view)
    .mockRejectedValueOnce(new Error("unavailable"));
  show();
  await waitFor(() =>
    expect(
      (screen.getByText("Review action") as HTMLButtonElement).disabled,
    ).toBe(false),
  );
  fireEvent.change(screen.getByLabelText("Reason"), {
    target: { value: "Documented local review for this organization" },
  });
  fireEvent.change(screen.getByLabelText("Case reference"), {
    target: { value: "CASE-123456" },
  });
  fireEvent.click(screen.getByText("Review action"));
  fireEvent.change(
    await screen.findByLabelText("Type the organization reference to confirm"),
    { target: { value: org } },
  );
  mocks.change.mockResolvedValueOnce({ id: "accepted-reference" });
  fireEvent.click(screen.getByText("Confirm change"));
  await screen.findByText(
    "Change recorded. Reference: accepted-reference. Refresh the current status before another action.",
  );
  expect(
    (screen.getByText("Review action") as HTMLButtonElement).disabled,
  ).toBe(true);
});
