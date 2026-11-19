import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type FormEvent,
} from "react";
import { Lock } from "lucide-react";
import { z } from "zod";
import {
  staffSession,
  staffOverview,
  staffRequest,
  passwordAccepted,
  mfaAccepted,
  signedOut,
  StaffError,
} from "@/api/staff";
import { integrationsSchema, type Integrations } from "@/api/integrations";
import { LovableAdminShell } from "./lovable/shell";
import { displayError } from "@/api/display-error";
type Staff = z.infer<typeof staffSession>;
type Overview = z.infer<typeof staffOverview>;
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
    [message, setMessage] = useState("");
  const epoch = useRef(0);
  const invalidateRequests = useCallback(() => {
    epoch.current++;
  }, []);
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
            setMessage(displayError(error));
            return;
          }
          setStaff(null);
          setOverview(undefined);
          setConnections(undefined);
          setMessage(
            error instanceof StaffError && [401, 403].includes(error.status)
              ? ""
              : displayError(error),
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
        displayError(error, phase === "password" ? "login" : "verification"),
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
        {phase === "mfa" && (
          <p className="mt-2 text-sm text-muted-foreground">
            Enter the six-digit code from your authenticator.
          </p>
        )}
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
                Email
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
        <a href="/app" className="mt-3 inline-block text-sm text-primary">
          Customer workspace
        </a>
      </Gate>
    );
  return (
    <LovableAdminShell
      key={`${staff.staff_id}:${staff.environment}`}
      staff={staff}
      overview={overview}
      connections={connections}
      onExpired={expireStaff}
      onLogout={() => void logout()}
    />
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
