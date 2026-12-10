import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Link, useNavigate, useLocation } from "@tanstack/react-router";
import {
  AlertOctagon,
  Building2,
  ChevronRight,
  Command,
  KeyRound,
  Menu,
  Moon,
  Search,
  Sun,
  X,
} from "lucide-react";
import { z } from "zod";
import { staffSession, staffOverview } from "@/api/staff";
import type { Integrations } from "@/api/integrations";
import { SECTIONS } from "./catalog";
import { CCContext, type CCState } from "./state";
import { Pill } from "./kit";
import { RecordsProvider, useRecords } from "./data";
import { OrgProfile } from "./org-profile";
import { OverviewSection, SECTION_COMPONENTS } from "./sections";
type Staff = z.infer<typeof staffSession>;
export function LovableAdminShell({
  staff,
  overview,
  connections,
  onExpired,
  onLogout,
}: {
  staff: Staff;
  overview: z.infer<typeof staffOverview> | undefined;
  connections: Integrations | undefined;
  onExpired: () => void;
  onLogout: () => void;
}) {
  const [dark, setDark] = useState(true);
  const toggleTheme = () => setDark((v) => !v);

  const env = staff.environment;
  const [range, setRange] = useState<CCState["range"]>("30d");
  const [network, setNetwork] = useState<CCState["network"]>("all");
  const [orgId, openOrg] = useState<string | null>(null);
  const [palette, setPalette] = useState(false);
  const [mobileNav, setMobileNav] = useState(false);
  const pathname = useLocation({ select: (s) => s.pathname });
  const current =
    SECTIONS.find((s) =>
      s.id === "overview"
        ? pathname === "/internal" || pathname === "/internal/"
        : pathname.startsWith(`/internal/${s.id}`),
    ) ?? SECTIONS[0]!;
  useEffect(() => setMobileNav(false), [pathname]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPalette((p) => !p);
      }
      if (e.key === "Escape") setPalette(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  const ctx: CCState = {
    env,
    range,
    setRange,
    network,
    setNetwork,
    orgId,
    openOrg,
    section: current.id,
    canRestrict: staff.permissions.includes("internal.organizations.restrict"),
    reauthenticate: onExpired,
  };

  const groups = [...new Set(SECTIONS.map((s) => s.group))];
  const ctl =
    "h-8 rounded-md border border-border bg-background px-2 text-xs outline-hidden focus:border-primary";

  const nav = (
    <nav className="flex flex-col gap-4 p-3" aria-label="Command Center">
      {groups.map((g) => (
        <div key={g}>
          <p className="px-2 pb-1 text-[10px] font-semibold uppercase tracking-[0.14em] text-muted-foreground">
            {g}
          </p>
          {SECTIONS.filter((s) => s.group === g).map((s) => (
            <Link
              key={s.id}
              to={s.id === "overview" ? "/internal" : "/internal/$section"}
              params={s.id === "overview" ? {} : { section: s.id }}
              aria-current={current.id === s.id ? "page" : undefined}
              className={`flex items-center gap-2.5 rounded-md px-2 py-1.5 text-[13px] transition-colors ${current.id === s.id ? "bg-primary/12 font-medium text-primary" : "text-muted-foreground hover:bg-secondary hover:text-foreground"}`}
            >
              {s.icon}
              <span className="truncate">{s.label}</span>
            </Link>
          ))}
        </div>
      ))}
    </nav>
  );

  return (
    <CCContext.Provider value={ctx}>
      <RecordsProvider
        canRead={staff.permissions.includes("internal.platform.read")}
        overview={overview}
        connections={connections}
        onExpired={onExpired}
      >
        <div className={dark ? "dark" : "cc-light"}>
          <div className="cc-root min-h-screen text-foreground">
            <aside className="fixed inset-y-0 left-0 z-30 hidden w-60 flex-col border-r border-border bg-sidebar lg:flex">
              <Brand />
              <div className="flex-1 overflow-y-auto">{nav}</div>
              <RoleFooter
                staffName={staff.name}
                canRestrict={staff.permissions.includes(
                  "internal.organizations.restrict",
                )}
                onLogout={onLogout}
              />
            </aside>
            {mobileNav && (
              <div className="fixed inset-0 z-50 lg:hidden">
                <button
                  aria-label="Close menu"
                  className="absolute inset-0 bg-overlay"
                  onClick={() => setMobileNav(false)}
                />
                <aside className="cc-fade relative flex h-full w-64 flex-col border-r border-border bg-sidebar">
                  <Brand />
                  <div className="flex-1 overflow-y-auto">{nav}</div>
                  <RoleFooter
                    staffName={staff.name}
                    canRestrict={staff.permissions.includes(
                      "internal.organizations.restrict",
                    )}
                    onLogout={onLogout}
                  />
                </aside>
              </div>
            )}
            <div className="lg:pl-60">
              <header className="cc-header">
                <div className="flex items-center gap-2 px-4 py-2.5">
                  <button
                    aria-label="Open menu"
                    onClick={() => setMobileNav(true)}
                    className="rounded-md p-1.5 hover:bg-secondary lg:hidden"
                  >
                    <Menu size={17} />
                  </button>
                  <div className="flex min-w-0 flex-1 items-center gap-1.5 text-sm">
                    <Link
                      to="/internal"
                      className="hidden text-muted-foreground hover:text-foreground sm:inline"
                    >
                      Command Center
                    </Link>
                    <ChevronRight
                      size={13}
                      className="hidden text-muted-foreground sm:inline"
                    />
                    <span className="truncate font-medium">
                      {current.label}
                    </span>
                  </div>
                  <button
                    onClick={() => setPalette(true)}
                    className={`${ctl} hidden min-w-[200px] items-center gap-2 text-muted-foreground md:inline-flex`}
                  >
                    <Search size={13} />
                    Search orgs, sections…
                    <kbd className="ml-auto rounded border border-border px-1 text-[10px]">
                      ⌘K
                    </kbd>
                  </button>
                  <button
                    aria-label="Search"
                    onClick={() => setPalette(true)}
                    className="rounded-md p-1.5 hover:bg-secondary md:hidden"
                  >
                    <Command size={16} />
                  </button>
                  <button
                    aria-label={
                      dark ? "Switch to light mode" : "Switch to dark mode"
                    }
                    onClick={toggleTheme}
                    className="rounded-md p-1.5 hover:bg-secondary"
                  >
                    {dark ? <Sun size={16} /> : <Moon size={16} />}
                  </button>
                </div>
                <div className="flex flex-wrap items-center gap-2 border-t border-border px-4 py-2">
                  <div
                    role="group"
                    aria-label="Environment"
                    className="inline-flex rounded-md border border-border p-0.5 text-xs"
                  >
                    <span className="rounded bg-info/15 px-2.5 py-1 capitalize text-info">
                      {env}
                    </span>
                  </div>
                  <select
                    aria-label="Time range"
                    className={ctl}
                    value={range}
                    onChange={(e) =>
                      setRange(e.target.value as CCState["range"])
                    }
                  >
                    {(["24h", "7d", "30d", "90d"] as const).map((r) => (
                      <option key={r} value={r}>
                        Last {r}
                      </option>
                    ))}
                  </select>
                  <select
                    aria-label="Network"
                    className={ctl}
                    value={network}
                    onChange={(e) =>
                      setNetwork(e.target.value as CCState["network"])
                    }
                  >
                    <option value="all">All networks</option>
                    <option value="solana">Solana</option>
                    <option value="base">Base</option>
                  </select>
                  <span className="ml-auto">
                    <Pill tone="ok" dot>
                      Signed in
                    </Pill>
                  </span>
                </div>
              </header>
              <main className="mx-auto max-w-[1400px] space-y-4 p-4 md:p-6">
                {current.id === "overview" ? (
                  <OverviewSection />
                ) : (
                  (() => {
                    const Page = SECTION_COMPONENTS[current.id];
                    return <Page />;
                  })()
                )}
              </main>
            </div>
            {palette && (
              <Palette onClose={() => setPalette(false)} openOrg={openOrg} />
            )}
            {orgId && (
              <OrgProfile orgId={orgId} onClose={() => openOrg(null)} />
            )}
          </div>
        </div>
      </RecordsProvider>
    </CCContext.Provider>
  );
}

function Brand() {
  return (
    <div className="flex items-center gap-2.5 border-b border-border px-4 py-3.5">
      <span
        className="grid h-8 w-8 place-items-center rounded-lg text-primary-foreground"
        style={{
          background: "var(--gradient-primary)",
          boxShadow: "var(--glow-primary)",
        }}
      >
        <KeyRound size={15} />
      </span>
      <div className="min-w-0">
        <p className="truncate text-sm font-semibold">Azums Command Center</p>
        <p className="text-[10px] font-semibold uppercase tracking-[0.14em] text-destructive">
          Restricted · Staff only
        </p>
      </div>
    </div>
  );
}
function RoleFooter({
  staffName,
  canRestrict,
  onLogout,
}: {
  staffName: string;
  canRestrict: boolean;
  onLogout: () => void;
}) {
  return (
    <div className="border-t border-border p-3 text-xs">
      <p>
        <span className="font-medium text-foreground">{staffName}</span>
        <br />
        <span className="text-muted-foreground">
          {canRestrict ? "Organization reviewer" : "Read-only administrator"}
        </span>
      </p>
      <Link
        to="/app"
        className="mt-2 inline-block text-muted-foreground hover:text-foreground"
      >
        Customer console
      </Link>
      <button
        onClick={onLogout}
        aria-label="Sign out of admin"
        className="ml-4 mt-2 text-muted-foreground hover:text-foreground"
      >
        Sign out
      </button>
    </div>
  );
}

function Palette({
  onClose,
  openOrg,
}: {
  onClose: () => void;
  openOrg: (id: string) => void;
}) {
  const { organizations } = useRecords();
  const [q, setQ] = useState("");
  const navigate = useNavigate();
  const items = useMemo(() => {
    const s = q.toLowerCase();
    const secs = SECTIONS.filter((x) =>
      (x.label + x.blurb).toLowerCase().includes(s),
    ).map((x) => ({
      key: x.id,
      label: x.label,
      hint: x.blurb,
      icon: x.icon,
      run: () =>
        x.id === "overview"
          ? navigate({ to: "/internal" })
          : navigate({ to: "/internal/$section", params: { section: x.id } }),
    }));
    const orgs = s
      ? organizations
          .filter((o) => (o.name + o.id).toLowerCase().includes(s))
          .slice(0, 5)
          .map((o) => ({
            key: o.id,
            label: o.name,
            hint: `${o.id}`,
            icon: <Building2 size={15} />,
            run: () => openOrg(o.id),
          }))
      : [];
    return [...secs, ...orgs];
  }, [q, organizations, navigate, openOrg]);
  const [active, setActive] = useState(0);
  return (
    <div
      className="fixed inset-0 z-[60] grid place-items-start justify-center px-4 pt-[12vh]"
      role="dialog"
      aria-modal
      aria-label="Command palette"
    >
      <button
        aria-label="Close"
        className="absolute inset-0 bg-overlay"
        onClick={onClose}
      />
      <div
        className="cc-card cc-fade relative w-full max-w-lg overflow-hidden"
        style={{ boxShadow: "var(--shadow-popup)" }}
      >
        <div className="flex items-center gap-2 border-b border-border px-3">
          <Search size={15} className="text-muted-foreground" />
          <input
            autoFocus
            value={q}
            onChange={(e) => {
              setQ(e.target.value);
              setActive(0);
            }}
            placeholder="Jump to a section or organization…"
            className="h-11 flex-1 bg-transparent text-sm outline-hidden"
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setActive((a) => Math.min(a + 1, items.length - 1));
              }
              if (e.key === "ArrowUp") {
                e.preventDefault();
                setActive((a) => Math.max(a - 1, 0));
              }
              if (e.key === "Enter") {
                items[active]?.run();
                onClose();
              }
            }}
          />
          <button aria-label="Close" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
        <ul className="max-h-80 overflow-y-auto p-1.5">
          {items.map((it, i) => (
            <li key={it.key}>
              <button
                onMouseEnter={() => setActive(i)}
                onClick={() => {
                  it.run();
                  onClose();
                }}
                className={`flex w-full items-center gap-3 rounded-md px-2.5 py-2 text-left text-sm ${i === active ? "bg-secondary" : ""}`}
              >
                <span className="text-muted-foreground">{it.icon}</span>
                <span className="min-w-0 flex-1 truncate">{it.label}</span>
                <span className="truncate text-xs text-muted-foreground">
                  {it.hint}
                </span>
              </button>
            </li>
          ))}
          {items.length === 0 && (
            <li className="px-3 py-6 text-center text-sm text-muted-foreground">
              No matches
            </li>
          )}
        </ul>
        <p className="flex gap-3 border-t border-border px-3 py-2 text-[11px] text-muted-foreground">
          <span>↑↓ navigate</span>
          <span>↵ open</span>
          <span>esc close</span>
          <span className="ml-auto">
            <AlertOctagon size={11} className="inline" /> Searches are not
            logged to analytics
          </span>
        </p>
      </div>
    </div>
  );
}
