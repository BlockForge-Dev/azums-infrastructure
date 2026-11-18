import { describe, expect, it } from "vitest";
import { checkoutDestination, money, checkoutSchema } from "./commercial";
describe("real commercial payment boundary", () => {
  it("formats exact large minor units without rounding or currency substitution", () => {
    expect(money("9007199254740993", "NGN")).toBe("NGN 90,071,992,547,409.93");
    expect(money("1", "GHS")).toBe("GHS 0.01");
    expect(money("60100", "XOF")).toBe("XOF 601");
    expect(() => money("60101", "XOF")).toThrow();
    expect(() => money("1.5", "USD")).toThrow();
  });
  it("allows only the genuine full-page Paystack checkout origin", () => {
    expect(
      checkoutDestination("https://checkout.paystack.com/opaque-original"),
    ).toBe("https://checkout.paystack.com/opaque-original");
    for (const value of [
      "https://checkout.paystack.com.evil.example/token",
      "https://checkout.paystack.com@evil.example/token",
      "http://checkout.paystack.com/token",
      "https://checkout.paystack.com:444/token",
      "https://checkout.paystack.com/",
      "https://checkout.paystack.com/token#secret",
    ]) {
      expect(() => checkoutDestination(value)).toThrow();
    }
  });
  it("cannot interpret a browser success flag as verified access", () => {
    expect(
      checkoutSchema.safeParse({ success: true, amount: 999, paid: true })
        .success,
    ).toBe(false);
  });
});
