import { describe, it, expect } from "vitest";
import { contactDraft, contactSchema } from "./contact";
const input = {
  businessName: "Acme & Sons",
  workEmail: "hello@example.test",
  website: "https://example.test",
  useCase: "Wallets",
  monthlyVolume: "Under $100k" as const,
  message: "We are building customer-controlled wallets.",
};
describe("customer-controlled contact draft", () => {
  it("encodes user text without creating extra mail recipients or headers", () => {
    const url = new URL(
      contactDraft({
        ...input,
        businessName:
          "Acme\r\nBcc: unexpected@example.test & cc=unexpected@example.test",
        message: "A sufficiently long enquiry &bcc=unexpected@example.test",
      }),
    );
    expect(url.searchParams.get("subject")).not.toMatch(/[\r\n]/);
    expect(url.protocol).toBe("mailto:");
    expect(url.pathname).toBe("support@getazums.com");
    expect([...url.searchParams.keys()]).toEqual(["subject", "body"]);
    expect(url.searchParams.get("body")).toContain(
      "&bcc=unexpected@example.test",
    );
  });
  it("refuses invalid email and executable website schemes", () => {
    expect(
      contactSchema.safeParse({ ...input, workEmail: "invalid" }).success,
    ).toBe(false);
    expect(() =>
      contactDraft({ ...input, website: "javascript:alert(1)" }),
    ).toThrow();
  });
  it("requires bounded fields and an explicit volume category", () => {
    expect(() => contactDraft({ ...input, message: "short" })).toThrow();
    expect(
      contactSchema.safeParse({ ...input, monthlyVolume: "unknown" }).success,
    ).toBe(false);
    expect(
      contactSchema.safeParse({ ...input, businessName: "a".repeat(121) })
        .success,
    ).toBe(false);
  });
});
