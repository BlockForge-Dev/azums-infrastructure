import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type FormEvent,
} from "react";
import { useLocation } from "@tanstack/react-router";
import {
  Lock,
  ShieldCheck,
  Building2,
  Users,
  Wallet,
  ReceiptText,
  LayoutDashboard,
  Activity,
  BadgeCheck,
  LifeBuoy,
  Radar,
  Ban,
  ScrollText,
  Server,
  PlugZap,
  FileSearch,
  LogOut,
  Menu,
  X,
  RefreshCw,
} from "lucide-react";
import { z } from "zod";
import {
  staffSession,
  staffOverview,
  staffRequest,
  passwordAccepted,
  mfaAccepted,
  signedOut,
  StaffError,
  type StaffSectionId,
} from "@/api/staff";
import { BrandMark } from "../brand";
import { integrationsSchema, type Integrations } from "@/api/integrations";
import { ConnectionsView } from "../connected/connections";
import { StaffSectionRecords } from "./section-records";
type Staff = z.infer<typeof staffSession>;
type Overview = z.infer<typeof staffOverview>;
const sections = [
  ["Operate", "Command Overview", LayoutDashboard, "overview"],
  ["Operate", "Organizations", Building2, "organizations"],
  ["Operate", "Payments Monitoring", Activity, "payments"],
  ["Operate", "Outcomes & Recovery", FileSearch, "outcomes"],
  ["Operate", "Support & Incidents", LifeBuoy, "support"],
  ["Govern", "Risk Intelligence", Radar, "risk"],
  ["Govern", "Compliance & KYB", BadgeCheck, "compliance"],
  ["Govern", "Account Enforcement", Ban, "enforcement"],
  ["Govern", "Audit & Security", ScrollText, "audit"],
  ["Platform", "Infrastructure", Server, "infrastructure"],
  ["Platform", "Wallets & Signing", Wallet, "wallets"],
  ["Platform", "Provider Integrations", PlugZap, "providers"],
  ["Platform", "Billing & Revenue", ReceiptText, "billing"],
] as const;
export function StaffConsole() {
  const [staff, setStaff] = useState<Staff | null>(null),
    [overview, setOverview] = useState<Overview>(),
    [connections, setConnections] = useState<Integrations>(),
    [loading, setLoading] = useState(true),
    [busy, setBusy] = useState(false),
    [phase, setPhase] = useState<"password" | "mfa">("password"),
    [email, setEmail] = useState(""),
    [password, setPassword] = useState(""),
    [code, setCode] = useState(""),
    [message, setMessage] = useState(""),
    [mobile, setMobile] = useState(false);
  const epoch = useRef(0);
  const invalidateRequests = useCallback(() => {
    epoch.current++;
  }, []);
  const pathname = useLocation({ select: (location) => location.pathname });
  const selectedSection =
    pathname.replace(/^\/internal\/?/, "").replace(/\/$/, "") || "overview";
  const currentSection = sections.find((s) => s[3] === selectedSection);
  const expireStaff = useCallback(() => {
    invalidateRequests();
    setStaff(null);
    setOverview(undefined);
    setConnections(undefined);
    setPhase("password");
    setMessage("Your staff session expired. Sign in again.");
  }, [invalidateRequests]);
  const refresh = useCallback(
    async (signal?: AbortSignal, checkProviders = true) => {
      const current = epoch.current;
      let verifiedSession = false;
      try {
        const session = await staffRequest(
          "session",
          staffSession,
          undefined,
          signal,
        );
        if (current !== epoch.current || signal?.aborted) return;
        if (session.expires_epoch * 1000 <= Date.now())
          throw Error("Staff session expired. Sign in again.");
        setStaff(session);
        verifiedSession = true;
        const data = await staffRequest(
          "overview",
          staffOverview,
          undefined,
          signal,
        );
        if (current === epoch.current && !signal?.aborted) setOverview(data);
        if (checkProviders) {
          const providers = await staffRequest(
            "integrations",
            integrationsSchema,
            undefined,
            signal,
          );
          if (current === epoch.current && !signal?.aborted)
            setConnections(providers);
        }
      } catch (error) {
        if (current === epoch.current && !signal?.aborted) {
          if (
            verifiedSession &&
            !(
              error instanceof StaffError &&
              (error.status === 401 || error.status === 403)
            )
          ) {
            setMessage(
              error instanceof Error
                ? error.message
                : "Some records could not be refreshed.",
            );
            return;
          }
          setStaff(null);
          setOverview(undefined);
          setConnections(undefined);
          setMessage(
            error instanceof Error ? error.message : "Staff sign-in required.",
          );
        }
      } finally {
        if (current === epoch.current && !signal?.aborted) setLoading(false);
      }
    },
    [],
  );
  useEffect(() => {
    const controller = new AbortController();
    void refresh(controller.signal);
    return () => {
      controller.abort();
      invalidateRequests();
    };
  }, [refresh, invalidateRequests]);
  const staffId = staff?.staff_id;
  useEffect(() => {
    if (!staffId) return;
    const controller = new AbortController();
    const timer = setInterval(
      () => void refresh(controller.signal, false),
      30000,
    );
    return () => {
      clearInterval(timer);
      controller.abort();
    };
  }, [staffId, refresh]);
  async function submit(event: FormEvent) {
    event.preventDefault();
    if (busy) return;
    epoch.current++;
    setBusy(true);
    setMessage("");
    try {
      if (phase === "password") {
        await staffRequest("auth/login", passwordAccepted, { email, password });
        setPhase("mfa");
      } else {
        await staffRequest("auth/mfa", mfaAccepted, { code });
        setPhase("password");
        await refresh();
      }
    } catch (error) {
      setMessage(
        error instanceof Error
          ? error.message
          : "Sign-in could not be completed.",
      );
    } finally {
      setPassword("");
      setCode("");
      setBusy(false);
    }
  }
  async function logout() {
    epoch.current++;
    setStaff(null);
    setOverview(undefined);
    setConnections(undefined);
    setPhase("password");
    setMessage("");
    setBusy(true);
    try {
      await staffRequest("auth/logout", signedOut, {});
    } catch {
      setMessage(
        "Sign-out could not be confirmed. Retry sign-out or close this browser.",
      );
    } finally {
      setBusy(false);
    }
  }
  if (loading)
    return (
      <Gate>
        <h1 className="text-lg font-semibold">Checking staff access…</h1>
      </Gate>
    );
  if (!staff)
    return (
      <Gate>
        <span className="mx-auto grid h-11 w-11 place-items-center rounded-xl bg-primary/10 text-primary">
          <Lock size={19} />
        </span>
        <h1 className="mt-4 text-xl font-semibold">
          {phase === "password"
            ? "Azums admin sign-in"
            : "Verify your authenticator"}
        </h1>
        <p className="mt-2 text-sm text-muted-foreground">
          {phase === "password"
            ? "Use your existing Azums password. Staff access requires an explicit grant and MFA."
            : "Enter the six-digit code from your Azums authenticator. This verification expires after five minutes."}
        </p>
        {message && (
          <p role="alert" className="mt-4 text-sm text-destructive">
            {message}
          </p>
        )}
        <form
          onSubmit={(event) => void submit(event)}
          className="mt-6 grid gap-4 text-left"
        >
          {phase === "password" ? (
            <>
              <label className="grid gap-1.5 text-sm">
                Staff email
                <input
                  required
                  type="email"
                  autoComplete="username"
                  className="rounded-lg border border-border bg-background px-3 py-2.5"
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                />
              </label>
              <label className="grid gap-1.5 text-sm">
                Password
                <input
                  required
                  type="password"
                  autoComplete="current-password"
                  className="rounded-lg border border-border bg-background px-3 py-2.5"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                />
              </label>
            </>
          ) : (
            <label className="grid gap-1.5 text-sm">
              Authenticator code
              <input
                required
                inputMode="numeric"
                autoComplete="one-time-code"
                pattern="[0-9]{6}"
                maxLength={6}
                className="rounded-lg border border-border bg-background px-3 py-2.5"
                value={code}
                onChange={(e) => setCode(e.target.value)}
              />
            </label>
          )}
          <button
            disabled={busy}
            className="rounded-lg bg-primary px-4 py-2.5 text-sm font-medium text-primary-foreground disabled:opacity-50"
          >
            {busy
              ? "Checking…"
              : phase === "password"
                ? "Sign in"
                : "Verify and open dashboard"}
          </button>
          {phase === "mfa" && (
            <button
              type="button"
              onClick={() => {
                setPhase("password");
                setCode("");
                setMessage("");
              }}
              className="text-center text-sm text-muted-foreground"
            >
              Start again
            </button>
          )}
        </form>
        <p className="mt-6 text-xs text-muted-foreground">
          Staging staff access · Customer ownership does not grant admin access.
        </p>
        <a href="/app" className="mt-3 inline-block text-sm text-primary">
          Customer workspace
        </a>
      </Gate>
    );
  const navigation = (
    <nav className="flex flex-col gap-4 p-3" aria-label="Command Center">
      {["Operate", "Govern", "Platform"].map((group) => (
        <div key={group}>
          <p className="px-2 pb-1 text-[10px] font-semibold uppercase tracking-widest text-muted-foreground">
            {group}
          </p>
          {sections
            .filter((s) => s[0] === group)
            .map(([, label, Icon, id]) => (
              <a
                key={id}
                href={id === "overview" ? "/internal" : `/internal/${id}`}
                onClick={() => setMobile(false)}
                aria-current={selectedSection === id ? "page" : undefined}
                className={`flex items-center gap-2.5 rounded-md px-2 py-1.5 text-[13px] font-medium transition-colors ${selectedSection === id ? "bg-primary/12 text-primary" : "text-muted-foreground hover:bg-secondary hover:text-foreground"}`}
              >
                <Icon size={15} />
                {label}
              </a>
            ))}
        </div>
      ))}
    </nav>
  );
  const brand = (
    <div className="flex items-center gap-2.5 border-b border-border px-4 py-3.5">
      <BrandMark />
      <div>
        <p className="text-sm font-semibold">Azums Command Center</p>
        <p className="text-[10px] uppercase tracking-widest text-destructive">
          Restricted ? Staff only
        </p>
      </div>
    </div>
  );
  return (
    <div className="dark">
      <div className="cc-root min-h-screen text-foreground">
        <aside className="fixed inset-y-0 left-0 z-30 hidden w-60 flex-col border-r border-border bg-sidebar lg:flex">
          {brand}
          <div className="flex-1 overflow-y-auto">{navigation}</div>
          <div className="border-t border-border p-4 text-xs">
            <p>{staff.name}</p>
            <p className="mt-1 text-muted-foreground">{staff.email}</p>
            <p className="mt-1 text-muted-foreground">
              Read-only administrator
            </p>
            <a className="mt-3 inline-block text-primary" href="/app">
              Customer workspace
            </a>
          </div>
        </aside>
        {mobile && (
          <div className="fixed inset-0 z-50 lg:hidden">
            <button
              aria-label="Dismiss navigation"
              className="absolute inset-0 bg-overlay"
              onClick={() => setMobile(false)}
            />
            <aside className="relative flex h-full w-64 flex-col border-r border-border bg-sidebar">
              {brand}
              <div className="min-h-0 flex-1 overflow-y-auto">{navigation}</div>
              <button
                aria-label="Close navigation"
                onClick={() => setMobile(false)}
                className="m-3 flex items-center gap-2"
              >
                <X size={16} />
                Close
              </button>
            </aside>
          </div>
        )}
        <div className="lg:pl-60">
          <header className="cc-header flex items-center gap-3 px-4 py-3">
            <button
              className="lg:hidden"
              aria-label="Open navigation"
              onClick={() => setMobile(true)}
            >
              <Menu size={18} />
            </button>
            <p className="flex-1 text-sm font-medium">
              {currentSection?.[1] ?? "Section not found"}
            </p>
            <span className="rounded-full border border-border px-3 py-1 text-xs">
              {staff.environment}
            </span>
            <button
              disabled={busy}
              onClick={() => void logout()}
              aria-label="Sign out of admin"
              className="rounded-lg border border-border p-2"
            >
              <LogOut size={16} />
            </button>
          </header>
          <main className="mx-auto max-w-[1400px] space-y-5 p-4 md:p-6">
            {message && (
              <p role="alert" className="text-sm text-destructive">
                {message}
              </p>
            )}
            {!currentSection ? (
              <section className="cc-card p-6">
                <h2 className="font-semibold">Section not found</h2>
                <a href="/internal" className="mt-3 inline-block text-primary">
                  Open overview
                </a>
              </section>
            ) : selectedSection !== "overview" &&
              selectedSection !== "providers" ? (
              <StaffSectionRecords
                key={`${staff.staff_id}:${selectedSection}`}
                id={selectedSection as StaffSectionId}
                environment={staff.environment}
                canRead={staff.permissions.includes("internal.platform.read")}
                onExpired={expireStaff}
              />
            ) : (
              <>
                <div>
                  <p className="text-xs uppercase tracking-widest text-primary">
                    Platform operations
                  </p>
                  <h2 className="mt-2 text-2xl font-semibold">
                    {selectedSection === "providers"
                      ? "Provider Integrations"
                      : `Welcome, ${staff.name}`}
                  </h2>
                  <p className="mt-2 text-sm text-muted-foreground">
                    Verified records from this {staff.environment} environment.
                  </p>
                </div>
                {selectedSection === "overview" &&
                  (overview ? (
                    <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
                      {[
                        ["Organizations", overview.organizations, Building2],
                        ["Registered users", overview.users, Users],
                        ["Customer testnet wallets", overview.wallets, Wallet],
                        [
                          "Verified test payment receipts",
                          overview.verified_test_payment_receipts,
                          ReceiptText,
                        ],
                      ].map(([label, count, Icon]) => {
                        const I = Icon as typeof Wallet;
                        return (
                          <article
                            key={label as string}
                            className="cc-card p-5"
                          >
                            <p className="flex items-center justify-between text-xs text-muted-foreground">
                              {label as string}
                              <I size={16} />
                            </p>
                            <p className="mt-3 text-3xl font-semibold">
                              {(count as number).toLocaleString("en-US")}
                            </p>
                          </article>
                        );
                      })}
                    </div>
                  ) : (
                    <p role="status">Loading the verified overview…</p>
                  ))}
                <section className="cc-card p-5">
                  <h3 className="mb-4 flex items-center gap-2 font-semibold">
                    <PlugZap size={18} className="text-primary" />
                    Connected platform
                  </h3>
                  {connections ? (
                    <ConnectionsView data={connections} />
                  ) : (
                    <p role="status" className="text-sm text-muted-foreground">
                      Checking provider connections...
                    </p>
                  )}
                  <p className="mt-4 text-xs text-muted-foreground">
                    Read-only checks are cached for up to one minute. RPC
                    network identity, Turnkey non-root identity and Paystack
                    test API access are checked. Signing, provisioning,
                    subscriptions, WebSockets and payments are not exercised.
                  </p>
                  <a
                    className="mt-4 mr-4 inline-block text-sm text-primary"
                    href="/site"
                  >
                    Public website
                  </a>
                  <a
                    className="mt-4 inline-block text-sm text-primary"
                    href="/app"
                  >
                    Customer workspace
                  </a>
                </section>
                <section className="cc-card p-5">
                  <h3 className="flex items-center gap-2 font-semibold">
                    <ShieldCheck size={18} className="text-primary" />
                    Your access
                  </h3>
                  <p className="mt-3 text-sm text-muted-foreground">
                    Password and MFA verified ?{" "}
                    {staff.permissions.includes("internal.platform.read")
                      ? "Platform record visibility"
                      : "Overview access"}{" "}
                    ? Session expires at{" "}
                    {new Date(staff.expires_epoch * 1000).toLocaleTimeString()}.
                  </p>
                  <p className="mt-2 text-sm text-muted-foreground">
                    Financial execution, account enforcement, signing, billing
                    changes and other administrative writes are unavailable.
                  </p>
                  <button
                    onClick={() => void refresh()}
                    className="mt-4 inline-flex items-center gap-2 rounded-lg border border-border px-3 py-2 text-sm"
                  >
                    <RefreshCw size={14} />
                    Refresh verified data
                  </button>
                </section>
              </>
            )}
          </main>
        </div>
      </div>
    </div>
  );
}
function Gate({ children }: { children: React.ReactNode }) {
  return (
    <div className="dark">
      <main className="cc-root grid min-h-screen place-items-center px-5 text-foreground">
        <div className="cc-card w-full max-w-md p-8 text-center">
          {children}
        </div>
      </main>
    </div>
  );
}
