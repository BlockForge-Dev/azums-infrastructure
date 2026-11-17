import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, call, operationPath, sessionSchema } from "./client";
import { contract, validate } from "./contract";
import { formatUnits, parseUnits, formatUsdMinor } from "./amounts";

afterEach(() => vi.unstubAllGlobals());
describe("exact financial units", () => {
  it.each([
    [6, "1", "1000000"],
    [6, "0.000001", "1"],
    [9, "1", "1000000000"],
    [18, "1", "1000000000000000000"],
    [6, "9007199254740993.000001", "9007199254740993000001"],
  ] as const)("round trips scale %s", (scale, decimal, raw) => {
    expect(parseUnits(decimal, scale)).toBe(raw);
    expect(parseUnits(formatUnits(raw, scale), scale)).toBe(raw);
  });
  it.each(["1e6", "-1", "+1", "01", ".1", "1.", "1,000", "NaN", "0.0000001"])(
    "rejects ambiguous amount %s",
    (value) => expect(() => parseUnits(value, 6)).toThrow(),
  );
  it("keeps USD and tokens distinct", () => {
    expect(formatUnits("1000000", 6)).toBe("1.000000");
    expect(formatUsdMinor("1000000")).toBe("$10000.00");
  });
});
describe("contract transport and authorization boundary", () => {
  it("has exactly 255 unchanged contracted operations", () =>
    expect(Object.keys(contract.operations)).toHaveLength(255));
  it("rejects path traversal and foreign URL injection before fetch", () =>
    expect(() =>
      operationPath("get_v1_checkout_token", { token: "../auth/me" }),
    ).toThrow());
  it("never sends credentials or tenant context to public checkout", async () => {
    const fetcher = vi
      .fn()
      .mockResolvedValue(new Response("{}", { status: 404 }));
    vi.stubGlobal("fetch", fetcher);
    await expect(
      call("get_v1_checkout_token", {
        params: { token: "a".repeat(64) },
        anonymous: true,
      }),
    ).rejects.toMatchObject({ status: 404 });
    expect(fetcher).toHaveBeenCalledOnce();
    const [path, options] = fetcher.mock.calls[0]!;
    expect(path).toBe("/v1/checkout/" + "a".repeat(64));
    expect(options.credentials).toBe("omit");
    expect(options.headers).not.toHaveProperty("Authorization");
    expect(options.headers).not.toHaveProperty("X-Azums-Environment");
  });
  it("sends same-origin session/CSRF and never retries a lost financial mutation", async () => {
    const fetcher = vi
      .fn()
      .mockRejectedValue(new TypeError("lost acknowledgment"));
    vi.stubGlobal("fetch", fetcher);
    await expect(
      call("post_v1_organizations_org_wallets", {
        params: { org: "11111111-1111-4111-8111-111111111111" },
        body: {
          customer_reference: "customer_1",
          network_id: "solana-mainnet",
          binding_id: "22222222-2222-4222-8222-222222222222",
        },
        idempotencyKey: "original_12345678",
      }),
    ).rejects.toMatchObject({ uncertain: true });
    expect(fetcher).toHaveBeenCalledOnce();
    const options = fetcher.mock.calls[0]![1];
    expect(options.credentials).toBe("same-origin");
    expect(options.redirect).toBe("error");
    expect(options.headers["X-Azums-CSRF"]).toBe("1");
    expect(options.headers["Idempotency-Key"]).toBe("original_12345678");
    expect(options.headers).not.toHaveProperty("Authorization");
  });
  it("does not echo a secret in an error response", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValue(
        new Response(
          JSON.stringify({
            code: "denied",
            message: "PRIVATE_VALUE",
            request_id: "request_1",
          }),
          { status: 403 },
        ),
      ),
    );
    try {
      await call("get_v1_auth_me");
      throw Error("Expected denial");
    } catch (e) {
      expect(e).toBeInstanceOf(ApiError);
      expect(String(e)).not.toContain("PRIVATE_VALUE");
    }
  });
  it("rejects forged live checkout capability", () =>
    expect(() =>
      validate(
        { $ref: "#/components/schemas/PublicCheckout" },
        { live_payments_enabled: true },
      ),
    ).toThrow());
  it("decodes no JWT or replacement-auth session", () =>
    expect(sessionSchema.safeParse({ token: "fake" }).success).toBe(false));
  it("does not accept both MFA credentials", () =>
    expect(() =>
      validate(
        { $ref: "#/components/schemas/MfaCode" },
        { code: "123456", recovery_code: "code" },
      ),
    ).toThrow());
});
