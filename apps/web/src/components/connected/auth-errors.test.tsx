import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { z } from "zod";
import { ApiError } from "@/api/client";
import { StaffError, staffRequest, staffSession } from "@/api/staff";
import { displayError } from "@/api/display-error";
import { StaffConsole } from "../internal/console";
import { ActionForm, ErrorNotice } from "./session";

vi.mock("@tanstack/react-router", () => ({
  useLocation: ({ select }: { select: (l: { pathname: string }) => string }) =>
    select({ pathname: "/internal" }),
}));
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("shows only the credential message for invalid customer sign-in", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(
      async () =>
        new Response(
          JSON.stringify({
            code: "internal_auth_failure",
            request_id: "private-diagnostic",
          }),
          { status: 401 },
        ),
    ),
  );
  render(
    <ActionForm
      operation="post_v1_auth_login"
      fields={["email", "password"]}
    />,
  );
  fireEvent.change(screen.getByLabelText("email"), {
    target: { value: "someone@example.test" },
  });
  fireEvent.change(screen.getByLabelText("password"), {
    target: { value: "wrong-password-for-test" },
  });
  fireEvent.submit(
    screen.getByRole("button", { name: "Continue" }).closest("form")!,
  );
  expect((await screen.findByRole("alert")).textContent).toBe(
    "Incorrect email or password.",
  );
  expect(
    screen.queryByText(/internal_auth_failure|private-diagnostic/),
  ).toBeNull();
});

it("keeps admin sign-in simple and hides access implementation details", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response("{}", { status: 401 })),
  );
  render(<StaffConsole />);
  await screen.findByRole("heading", { name: "Azums admin sign-in" });
  expect(screen.queryByRole("alert")).toBeNull();
  expect(
    screen.queryByText(
      /explicit grant|Customer ownership|Staff access requires/,
    ),
  ).toBeNull();
  fireEvent.change(screen.getByLabelText("Email"), {
    target: { value: "someone@example.test" },
  });
  fireEvent.change(screen.getByLabelText("Password"), {
    target: { value: "wrong-password-for-test" },
  });
  fireEvent.submit(
    screen.getByRole("button", { name: "Sign in" }).closest("form")!,
  );
  expect((await screen.findByRole("alert")).textContent).toBe(
    "Incorrect email or password.",
  );
});

it("never renders schema diagnostics or internal error metadata", () => {
  const parsed = z
    .object({ permissions: z.array(z.literal("internal.overview.read")) })
    .safeParse({ permissions: ["internal.platform.read"] });
  expect(parsed.success).toBe(false);
  const { rerender } = render(<ErrorNotice error={parsed.error} />);
  expect(screen.getByRole("alert").textContent).toBe(
    "Something went wrong. Please try again.",
  );
  rerender(
    <ErrorNotice
      error={
        new ApiError(
          500,
          "secret_internal_code",
          "private-request",
          false,
          "database-details",
        )
      }
    />,
  );
  expect(screen.getByRole("alert").textContent).toBe(
    "Something went wrong. Please try again.",
  );
});

it("converts an incompatible staff response into a safe error", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(
      async () =>
        new Response(JSON.stringify({ permissions: ["private.scope"] }), {
          status: 200,
        }),
    ),
  );
  await expect(staffRequest("session", staffSession)).rejects.toBeInstanceOf(
    StaffError,
  );
});

it("preserves safe messages for verification, throttling and uncertain financial results", () => {
  expect(displayError(new StaffError(403), "verification")).toBe(
    "Incorrect verification code.",
  );
  expect(displayError(new StaffError(429), "login")).toMatch(/Please wait/);
  expect(
    displayError(new ApiError(0, "transport_failure", undefined, true)),
  ).toBe(
    "We couldn't confirm the result. Check the original request before trying again.",
  );
  expect(
    displayError(new Error("SQL SELECT password_hash FROM iam_users"), "login"),
  ).toBe("Unable to sign in. Please try again.");
});
