import { afterEach, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import {
  changeRestriction,
  loadRestriction,
  restrictionResult,
  restrictionView,
} from "./staff-restrictions";
import { staffSession } from "./staff";

const org = "11111111-1111-4111-8111-111111111111";
const other = "22222222-2222-4222-8222-222222222222";
const body = {
  expected_revision: 2,
  state: "suspended" as const,
  reason: "Documented review of this organization",
  case_reference: "CASE-123456",
};
const result = {
  id: other,
  organization_id: org,
  previous_state: "restricted",
  state: "suspended",
  revision: 3,
  case_reference: body.case_reference,
  accepted: true,
  customer_signing_authority_granted: false,
  real_money_enabled: false,
};
afterEach(() => vi.unstubAllGlobals());

it("submits the frozen revision and original key once with staff cookie and CSRF protection", async () => {
  const fetch = vi.fn().mockResolvedValue(new Response(JSON.stringify(result)));
  vi.stubGlobal("fetch", fetch);
  expect(
    await changeRestriction(org, "restriction_original_123", body),
  ).toEqual(result);
  expect(fetch).toHaveBeenCalledTimes(1);
  expect(fetch).toHaveBeenCalledWith(
    `/v1/internal/organizations/${org}/restrictions`,
    expect.objectContaining({
      method: "POST",
      credentials: "same-origin",
      redirect: "error",
      cache: "no-store",
      headers: expect.objectContaining({
        "Idempotency-Key": "restriction_original_123",
        "X-Azums-CSRF": "1",
      }),
      body: JSON.stringify(body),
    }),
  );
});
it.each([
  { organization_id: other },
  { revision: 4 },
  { state: "reinstated" },
  { accepted: false },
])("rejects mismatched or unaccepted transition evidence %j", async (patch) => {
  vi.stubGlobal(
    "fetch",
    vi
      .fn()
      .mockResolvedValue(new Response(JSON.stringify({ ...result, ...patch }))),
  );
  await expect(
    changeRestriction(org, "restriction_original_123", body),
  ).rejects.toMatchObject({ status: 502 });
});
it("does not retry an uncertain submission or invent an accepted result", async () => {
  const fetch = vi.fn().mockRejectedValue(new TypeError("connection lost"));
  vi.stubGlobal("fetch", fetch);
  await expect(
    changeRestriction(org, "restriction_original_123", body),
  ).rejects.toThrow("connection lost");
  expect(fetch).toHaveBeenCalledTimes(1);
});
it("refuses foreign organization views and malformed organization/key input", async () => {
  const fetch = vi.fn().mockResolvedValue(
    new Response(
      JSON.stringify({
        organization_id: other,
        state: "active",
        revision: 0,
        new_financial_work_allowed: true,
        can_write: true,
        limit: 50,
        recent_mfa_required: true,
        customer_signing_authority_granted: false,
        real_money_enabled: false,
        history: [],
      }),
    ),
  );
  vi.stubGlobal("fetch", fetch);
  await expect(loadRestriction(org)).rejects.toMatchObject({ status: 502 });
  await expect(loadRestriction("../other")).rejects.toMatchObject({
    status: 400,
  });
  await expect(changeRestriction(org, "bad", body)).rejects.toMatchObject({
    status: 400,
  });
  expect(fetch).toHaveBeenCalledTimes(1);
});
const wire = process.env["AZUMS_STAFF_RESTRICTION_WIRE_FILE"];
it.runIf(Boolean(wire))(
  "accepts the actual Rust lifecycle view, saved transition and explicit reviewer session",
  () => {
    const report = JSON.parse(readFileSync(wire!, "utf8"));
    const proof = report.cases.find(
      (c: { case?: string }) =>
        c.case === "approved_staff_restriction_lifecycle",
    );
    expect(proof?.status).toBe("PASS");
    expect(restrictionView.parse(proof.view).state).toBe("active");
    expect(restrictionResult.parse(proof.first_transition).state).toBe(
      "under_review",
    );
    expect(staffSession.parse(proof.reviewer_session).permissions).toContain(
      "internal.organizations.restrict",
    );
  },
);
