import { createFileRoute, Outlet } from "@tanstack/react-router";
import { SessionGate } from "@/components/connected/session";
import { ConnectedShell } from "@/components/connected/shell";
export const Route = createFileRoute("/app")({
  component: () => (
    <SessionGate>
      <ConnectedShell>
        <Outlet />
      </ConnectedShell>
    </SessionGate>
  ),
});
