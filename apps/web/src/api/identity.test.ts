import { afterEach, describe, expect, it, vi } from "vitest";
import { identity, accessSchema, secretSchema } from "./identity";
import { ApiError } from "./client";
afterEach(() => vi.unstubAllGlobals());
const org = "fe99d3cb-730e-47d8-8888-059b8c1a3a28";
describe("real IAM deployment boundaries", () => {
  it("issues a staging credential with actual typed environment and CSRF, once", async () => {
    const fetch = vi.fn().mockResolvedValue(
      new Response(
        JSON.stringify({
          id: org,
          secret: "azums_staging_" + "a".repeat(64),
          shown_once: true,
          environment: "staging",
          scopes: ["organization:read"],
        }),
        { status: 201 },
      ),
    );
    vi.stubGlobal("fetch", fetch);
    await identity.createKey(org, {
      name: "Test integration",
      environment: "staging",
      expires_in_seconds: 86400,
      scopes: ["organization:read"],
    });
    expect(fetch).toHaveBeenCalledTimes(1);
    const [path, request] = fetch.mock.calls[0]!;
    expect(path).toBe(`/v1/organizations/${org}/keys`);
    expect(JSON.parse(request.body).environment).toBe("staging");
    expect(request.headers["X-Azums-CSRF"]).toBe("1");
    expect(request.credentials).toBe("same-origin");
    expect(request.redirect).toBe("error");
  });
  it("treats lost create responses as uncertain without retrying", async () => {
    const fetch = vi.fn().mockRejectedValue(new TypeError("connection lost"));
    vi.stubGlobal("fetch", fetch);
    await expect(
      identity.createKey(org, {
        name: "Test integration",
        environment: "staging",
        expires_in_seconds: 86400,
        scopes: ["organization:read"],
      }),
    ).rejects.toMatchObject({ uncertain: true });
    expect(fetch).toHaveBeenCalledTimes(1);
  });
  it("does not turn a rejected invitation into success", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValue(new Response("{}", { status: 402 })),
    );
    await expect(
      identity.invite(org, {
        email: "recipient@example.test",
        role: "developer",
      }),
    ).rejects.toBeInstanceOf(ApiError);
  });
  it("rejects mock environments, unsupported permissions and fake secrets", () => {
    expect(
      accessSchema.safeParse({
        environment: "sandbox",
        access_mode: "developer_free",
      }).success,
    ).toBe(false);
    expect(
      secretSchema.safeParse({
        id: org,
        secret: "sample-key",
        shown_once: true,
        environment: "staging",
        scopes: [],
      }).success,
    ).toBe(false);
  });
  it("rejects a secret whose prefix differs from its deployment", () => {
    expect(
      secretSchema.safeParse({
        id: org,
        secret: "azums_live_" + "a".repeat(64),
        shown_once: true,
        environment: "staging",
        scopes: ["organization:read"],
      }).success,
    ).toBe(false);
  });
});
