import { afterEach, describe, it, expect, vi } from "vitest";
import {
  contactSchema,
  submitEnquiry,
  VOLUME_OPTIONS,
  USE_CASES,
} from "./contact";
import contract from "../../../../../docs/contracts/real-service.openapi.json";
const input = {
  businessName: "Acme & Sons",
  workEmail: "hello@example.test",
  website: "https://example.test",
  useCase: "Wallets" as const,
  monthlyVolume: "Under $100k" as const,
  message: "We are building customer-controlled wallets.",
  consent: true as const,
  companyFax: "",
};
const id = "b9b6bb5c-eeb2-40e1-a630-294c4aa3033a";
afterEach(() => vi.unstubAllGlobals());
describe("real website request boundary", () => {
  it("explains missing privacy acknowledgement in plain language", () => {
    const parsed = contactSchema.safeParse({ ...input, consent: false });
    expect(parsed.success).toBe(false);
    if (!parsed.success)
      expect(
        parsed.error.issues.find((issue) => issue.path[0] === "consent")
          ?.message,
      ).toBe("Please read and accept the website privacy notice");
  });
  it("uses the exact Rust use-case and volume values, including Unicode ranges", () => {
    const input =
      contract.paths["/v1/public/beta-requests"].post.requestBody.content[
        "application/json"
      ].schema.properties;
    expect([...VOLUME_OPTIONS]).toEqual(input.monthlyVolume.enum);
    expect([...USE_CASES]).toEqual(input.useCase.enum);
  });
  it("requires consent, bounded fields, an actual use case and a safe company URL", () => {
    for (const patch of [
      { consent: false },
      { businessName: "Acme\r\nBcc: injected@example.test" },
      { workEmail: "invalid" },
      { website: "javascript:alert(1)" },
      { website: "https://user:password@example.test" },
      { message: "short" },
      { monthlyVolume: "unknown" },
      { useCase: "unknown" },
      { companyFax: "bot" },
      { businessName: "a".repeat(121) },
    ])
      expect(contactSchema.safeParse({ ...input, ...patch }).success).toBe(
        false,
      );
  });
  it("posts to Rust with no customer credentials and an original request identifier", async () => {
    const fetch = vi.fn().mockResolvedValue(
      new Response(JSON.stringify({ id, status: "received" }), {
        status: 202,
      }),
    );
    vi.stubGlobal("fetch", fetch);
    await expect(submitEnquiry(input, id)).resolves.toEqual({
      id,
      status: "received",
    });
    expect(fetch).toHaveBeenCalledWith(
      "/v1/public/beta-requests",
      expect.objectContaining({
        method: "POST",
        credentials: "omit",
        redirect: "error",
        cache: "no-store",
        headers: {
          "Content-Type": "application/json",
          "X-Azums-CSRF": "1",
          "Idempotency-Key": id,
        },
      }),
    );
    expect(JSON.parse(fetch.mock.calls[0]![1].body)).toMatchObject(input);
  });
  it("retries the original identifier and details instead of creating duplicate requests", async () => {
    const fetch = vi
      .fn()
      .mockRejectedValueOnce(new TypeError("connection reset"))
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ id, status: "received" }), {
          status: 200,
        }),
      );
    vi.stubGlobal("fetch", fetch);
    await expect(submitEnquiry(input, id)).rejects.toThrow("could not confirm");
    await expect(submitEnquiry(input, id)).resolves.toEqual({
      id,
      status: "received",
    });
    expect(fetch.mock.calls[0]![1].body).toBe(fetch.mock.calls[1]![1].body);
    expect(fetch.mock.calls[0]![1].headers).toEqual(
      fetch.mock.calls[1]![1].headers,
    );
  });
  it("never claims success on an error or fabricated acceptance payload", async () => {
    const fetch = vi
      .fn()
      .mockResolvedValueOnce(new Response("{}", { status: 503 }))
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ status: "sent" }), { status: 202 }),
      );
    vi.stubGlobal("fetch", fetch);
    await expect(submitEnquiry(input, id)).rejects.toThrow(
      "temporarily unavailable",
    );
    await expect(submitEnquiry(input, id)).rejects.toThrow("could not confirm");
  });
  it("does not send invalid form data or identifiers", async () => {
    const fetch = vi.fn();
    vi.stubGlobal("fetch", fetch);
    await expect(
      submitEnquiry({ ...input, workEmail: "invalid" }, id),
    ).rejects.toThrow();
    await expect(submitEnquiry(input, "invalid")).rejects.toThrow();
    expect(fetch).not.toHaveBeenCalled();
  });
});
