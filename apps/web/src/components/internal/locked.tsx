import { Lock } from "lucide-react";
export function LockedCommandCenter() {
  return (
    <div className="dark">
      <div className="cc-root grid min-h-screen place-items-center px-5 text-foreground">
        <div className="cc-card max-w-md p-8 text-center">
          <span className="mx-auto grid h-11 w-11 place-items-center rounded-xl bg-destructive/10 text-destructive">
            <Lock size={18} />
          </span>
          <h1 className="mt-4 text-lg font-semibold">
            Command Center unavailable
          </h1>
          <p className="mt-2 text-sm text-muted-foreground">
            Staff authentication and administrative APIs are not connected. No
            internal data or administrative actions are available.
          </p>
          <p className="mt-4 text-sm text-muted-foreground">
            Customer workspace ownership does not grant staff access.
          </p>
          <a
            href="/app"
            className="mt-5 inline-flex rounded-lg border border-border px-4 py-2 text-sm font-medium"
          >
            Return to your workspace
          </a>
          <p className="mt-6 text-[11px] uppercase tracking-widest text-muted-foreground">
            Azums Command Center · Restricted
          </p>
        </div>
      </div>
    </div>
  );
}
