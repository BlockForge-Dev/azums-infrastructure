import { StrictMode } from "react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { SessionGate, useSession } from "./session";

const api = vi.hoisted(() => ({ getSession: vi.fn() }));
vi.mock("@/api/client", () => ({
  getSession: api.getSession,
  call: vi.fn(),
  callOperation: vi.fn(),
  ApiError: class extends Error {},
}));
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
  sessionStorage.clear();
});
const identity = (id: string) => ({
  user: {
    id,
    display_name: id,
    email: `${id}@example.test`,
    email_verified: true,
    mfa_enabled: true,
    mfa_verified: true,
  },
  organizations: [{ id: `org-${id}`, name: id, status: "active" }],
});
function Workspace() {
  const { session, refresh } = useSession();
  return (
    <>
      <p>Current user: {session.user.id}</p>
      <button onClick={() => void refresh()}>Refresh identity</button>
    </>
  );
}
it("never accepts a stale identity after Strict Mode cleanup and another refresh", async () => {
  const resolve: Array<(value: ReturnType<typeof identity>) => void> = [];
  api.getSession.mockImplementation(
    () => new Promise((done) => resolve.push(done)),
  );
  render(
    <StrictMode>
      <QueryClientProvider client={new QueryClient()}>
        <SessionGate>
          <Workspace />
        </SessionGate>
      </QueryClientProvider>
    </StrictMode>,
  );
  expect(resolve).toHaveLength(2);
  await act(async () => resolve[1]!(identity("current")));
  expect(screen.getByText("Current user: current")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Refresh identity" }));
  expect(resolve).toHaveLength(3);
  await act(async () => resolve[0]!(identity("obsolete")));
  expect(screen.queryByText("Current user: obsolete")).toBeNull();
  await act(async () => resolve[2]!(identity("current")));
  expect(screen.getByText("Current user: current")).toBeTruthy();
  expect(api.getSession).toHaveBeenCalledTimes(3);
});
