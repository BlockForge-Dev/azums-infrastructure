import { afterEach, expect, it, vi } from "vitest";
import { fireEvent, render, screen, cleanup } from "@testing-library/react";
import type { ReactNode } from "react";
vi.mock("@tanstack/react-router", () => ({
  Link: ({ to, children, ...props }: { to: string; children: ReactNode }) => (
    <a href={to} {...props}>
      {children}
    </a>
  ),
}));
import { LandingPage } from "./landing-page";
afterEach(cleanup);
it("distinguishes the Solana USDT route from USDC cross-chain workflows", () => {
  render(<LandingPage />);
  fireEvent.click(screen.getByRole("tab", { name: /USDT/ }));
  expect(screen.getByRole("tabpanel").textContent).toContain(
    "USDT stays on Solana; no USDT CCTP route",
  );
  expect(screen.getByRole("tabpanel").textContent).toContain(
    "Do not send funds",
  );
  fireEvent.click(screen.getByRole("tab", { name: /USDC.*Base/ }));
  expect(screen.getByRole("tabpanel").textContent).toContain(
    "USDC workflows between Solana and Base",
  );
});
it("connects the local landing page to the real console and uses the approved Zoho contact without a fake form", () => {
  render(<LandingPage />);
  expect(
    screen.getAllByRole("link").some((a) => a.getAttribute("href") === "/app"),
  ).toBe(true);
  expect(
    screen.getByRole("link", { name: "support@getazums.com" }),
  ).toHaveAttribute("href", "mailto:support@getazums.com");
  expect(document.querySelector("form")).toBeNull();
});
