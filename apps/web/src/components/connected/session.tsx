import {
  createContext,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { useQueryClient } from "@tanstack/react-query";
import {
  ApiError,
  call,
  callOperation,
  getSession,
  type Organization,
  type Session,
} from "@/api/client";
import { z } from "zod";
import type { OperationId } from "@/api/generated";
import { BrandMark } from "../brand";
import { PendingRequests } from "@/api/pending";

type SessionContext = {
  session: Session;
  org: Organization;
  select: (id: string) => void;
  logout: () => Promise<void>;
  expired: () => void;
  pending: PendingRequests;
  refresh: () => Promise<void>;
};
const Context = createContext<SessionContext | null>(null);
export function useSession() {
  const value = useContext(Context);
  if (!value) throw new Error("Session required");
  return value;
}
export function ErrorNotice({ error }: { error: unknown }) {
  if (!error) return null;
  return (
    <div className="connected-alert" role="alert">
      <strong>
        {error instanceof Error ? error.message : "Request unavailable"}
      </strong>
      {error instanceof ApiError && (
        <small>
          {error.code}
          {error.requestId ? ` · Request ${error.requestId}` : ""}
          {error.retryAfter ? ` · Retry-After: ${error.retryAfter}` : ""}
        </small>
      )}
    </div>
  );
}

export function SessionGate({ children }: { children: ReactNode }) {
  const cache = useQueryClient();
  const [session, setSession] = useState<Session | null>(null);
  const [orgId, setOrgId] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<unknown>(null);
  const epoch = useRef(0);
  const pending = useRef(new PendingRequests());
  async function refresh() {
    const current = ++epoch.current;
    setLoading(true);
    setError(null);
    void cache.cancelQueries();
    cache.clear();
    try {
      const value = await getSession();
      if (current === epoch.current) {
        setSession(value);
        // Paystack returns through a full-page navigation. Restore only a
        // workspace still present in the newly authenticated membership list.
        const remembered = sessionStorage.getItem(
          `azums-workspace:${value.user.id}`,
        );
        if (
          remembered &&
          value.organizations.some((org) => org.id === remembered)
        )
          setOrgId(remembered);
      }
    } catch (e) {
      if (current === epoch.current) {
        setSession(null);
        if (!(e instanceof ApiError && e.status === 401)) setError(e);
      }
    } finally {
      if (current === epoch.current) setLoading(false);
    }
  }
  useEffect(() => {
    void refresh();
    return () => {
      epoch.current = -1;
    };
  }, []);
  function expired() {
    epoch.current++;
    void cache.cancelQueries();
    cache.clear();
    setSession(null);
    setOrgId("");
  }
  async function logout() {
    try {
      await call("post_v1_auth_logout");
      expired();
    } catch (e) {
      expired();
      setError(e);
    } // Never retain displayed data after logout failure.
  }
  const org =
    session?.organizations.find((o) => o.id === orgId) ??
    session?.organizations[0];
  if (loading)
    return (
      <AuthFrame>
        <h1>Opening your workspace</h1>
        <p role="status">Checking your Azums session…</p>
      </AuthFrame>
    );
  if (
    !session ||
    !session.user.email_verified ||
    !session.user.mfa_verified ||
    !session.user.mfa_enabled
  )
    return (
      <AuthFlow
        session={session}
        refresh={refresh}
        error={error}
        logout={logout}
      />
    );
  if (!org)
    return (
      <AuthFrame>
        <h1>Create your workspace</h1>
        <p>
          Your identity is verified. Create an organization or accept an
          invitation.
        </p>
        <ActionForm
          operation="post_v1_organizations"
          fields={["name"]}
          onDone={refresh}
        />
        <ActionForm
          operation="post_v1_invitations_accept"
          fields={["token"]}
          onDone={refresh}
        />
        <button onClick={() => void logout()}>Sign out</button>
      </AuthFrame>
    );
  if (org.status !== "active")
    return (
      <AuthFrame>
        <h1>Workspace unavailable</h1>
        <p>This organization is {org.status}.</p>
        <select
          aria-label="Organization"
          value={org.id}
          onChange={(e) => setOrgId(e.target.value)}
        >
          {session.organizations.map((o) => (
            <option key={o.id} value={o.id}>
              {o.name}
            </option>
          ))}
        </select>
        <button onClick={() => void logout()}>Sign out</button>
      </AuthFrame>
    );
  return (
    <Context.Provider
      value={{
        session,
        org,
        select: (id) => {
          if (!session.organizations.some((org) => org.id === id)) return;
          sessionStorage.setItem(`azums-workspace:${session.user.id}`, id);
          void cache.cancelQueries();
          cache.clear();
          setOrgId(id);
        },
        logout,
        expired,
        pending: pending.current,
        refresh,
      }}
    >
      <div key={`${session.user.id}:${org.id}`}>{children}</div>
    </Context.Provider>
  );
}
function AuthFrame({ children }: { children: ReactNode }) {
  return (
    <main className="auth-frame">
      <a className="brand" href="/site">
        <BrandMark />
        azums<span>®</span>
      </a>
      <section className="auth-card">{children}</section>
      <p className="text-muted-foreground">
        Secure account access - Email verification and MFA
      </p>
    </main>
  );
}
function AuthFlow({
  session,
  refresh,
  error,
  logout,
}: {
  session: Session | null;
  refresh: () => Promise<void>;
  error: unknown;
  logout: () => Promise<void>;
}) {
  const [register, setRegister] = useState(false);
  const [recovery, setRecovery] = useState(false);
  const [secret, setSecret] = useState("");
  const [codes, setCodes] = useState<string[]>([]);
  const [enrollError, setEnrollError] = useState<unknown>(null);
  const [enrolling, setEnrolling] = useState(false);
  async function enroll() {
    setEnrolling(true);
    setEnrollError(null);
    try {
      const data = await call("post_v1_auth_mfa_enroll");
      const parsed = z
        .object({ secret: z.string(), expires_in_seconds: z.literal(600) })
        .parse(data);
      setSecret(parsed.secret);
    } catch {
      setEnrollError(
        new Error(
          "Enrollment unavailable. Refresh your session before retrying.",
        ),
      );
    } finally {
      setEnrolling(false);
    }
  }
  return (
    <AuthFrame>
      <h1>
        {!session
          ? register
            ? "Create your Azums account"
            : "Welcome back"
          : !session.user.email_verified
            ? "Verify your email"
            : !session.user.mfa_enabled
              ? "Protect your account"
              : "Verify your sign-in"}
      </h1>
      <ErrorNotice error={error ?? enrollError} />
      {!session ? (
        <>
          <p>Sign in with your existing Azums account.</p>
          {import.meta.env["VITE_AZUMS_HOSTED_PILOT"] === "true" && (
            <p>
              This private deployment is open to approved pilot addresses.
              Contact support@getazums.com to request access. Live transfers are
              disabled.
            </p>
          )}
          <ActionForm
            key={String(register)}
            operation={
              register ? "post_v1_auth_register" : "post_v1_auth_login"
            }
            fields={
              register
                ? ["display_name", "email", "password"]
                : ["email", "password"]
            }
            onDone={refresh}
          />
          <button
            className="text-button"
            onClick={() => setRegister(!register)}
          >
            {register
              ? "Already have an account? Sign in"
              : "Create an account"}
          </button>
        </>
      ) : !session.user.email_verified ? (
        <>
          <p>
            {session.user.email_verification_mode === "smtp"
              ? "Enter the verification code sent to your email. Check your spam folder if needed."
              : "Enter the verification token from the configured local delivery channel. Live email delivery is not configured."}
          </p>
          <ActionForm
            operation="post_v1_auth_verify-email"
            fields={["token"]}
            onDone={refresh}
          />
          <ActionForm
            operation="post_v1_auth_resend-verification"
            fields={[]}
            label="Resend verification"
          />
        </>
      ) : !session.user.mfa_enabled ? (
        <>
          {codes.length > 0 ? (
            <>
              <h2>Save your recovery codes</h2>
              <p>
                These codes are shown once. Store them securely before
                continuing.
              </p>
              <pre className="one-time-secret">{codes.join("\n")}</pre>
              <button
                onClick={() => {
                  setCodes([]);
                  void refresh();
                }}
              >
                I have saved my recovery codes
              </button>
            </>
          ) : !secret ? (
            <button disabled={enrolling} onClick={() => void enroll()}>
              Set up authenticator
            </button>
          ) : (
            <>
              <p>
                Add this secret to your authenticator. It expires after ten
                minutes. Keep it private.
              </p>
              <code className="one-time-secret">{secret}</code>
              <ActionForm
                operation="post_v1_auth_mfa_confirm"
                fields={["code"]}
                onResult={(value) => {
                  const parsed = z
                    .object({
                      recovery_codes: z.array(z.string()),
                      mfa_verified: z.literal(true),
                    })
                    .parse(value);
                  setSecret("");
                  setCodes(parsed.recovery_codes);
                }}
              />
              {codes.length > 0 && (
                <>
                  <h2>Save your recovery codes</h2>
                  <p>
                    These codes are shown once. Store them securely before
                    continuing.
                  </p>
                  <pre className="one-time-secret">{codes.join("\n")}</pre>
                  <button
                    onClick={() => {
                      setCodes([]);
                      void refresh();
                    }}
                  >
                    I have saved my recovery codes
                  </button>
                </>
              )}
            </>
          )}
        </>
      ) : (
        <>
          <p>Use a fresh authenticator code or an unused recovery code.</p>
          <ActionForm
            key={String(recovery)}
            operation="post_v1_auth_mfa_verify"
            fields={[recovery ? "recovery_code" : "code"]}
            onDone={refresh}
          />
          <button
            className="text-button"
            onClick={() => setRecovery(!recovery)}
          >
            {recovery ? "Use authenticator" : "Use a recovery code"}
          </button>
        </>
      )}
      {session && (
        <button className="text-button" onClick={() => void logout()}>
          Sign out
        </button>
      )}
    </AuthFrame>
  );
}
// Auth inputs and one-time outputs live only in component memory; never query cache/storage.
export function ActionForm({
  operation,
  fields,
  label = "Continue",
  onDone,
  onResult,
}: {
  operation: OperationId;
  fields: string[];
  label?: string;
  onDone?: () => Promise<void>;
  onResult?: (value: unknown) => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState(false);
  return (
    <form
      className="connected-form"
      onSubmit={async (e) => {
        e.preventDefault();
        const form = e.currentTarget;
        const values = Object.fromEntries(new FormData(form).entries());
        setBusy(true);
        setError(null);
        try {
          const value = await callOperation(operation, {
            body: fields.length ? values : undefined,
          });
          form.reset();
          onResult?.(value);
          setDone(true);
          if (onDone) await onDone();
        } catch (err) {
          setError(err);
        } finally {
          setBusy(false);
        }
      }}
    >
      {fields.map((field) => (
        <label key={field}>
          {(
            {
              display_name: "Your name",
              email: "Work email",
              password: "Password",
              code: "Authenticator code",
              recovery_code: "Recovery code",
              name: "Workspace name",
              token: "Verification or invitation token",
            } as Record<string, string>
          )[field] ?? field}
          <input
            name={field}
            aria-label={field}
            required
            type={
              field === "password"
                ? "password"
                : field === "email"
                  ? "email"
                  : "text"
            }
            autoComplete={
              field === "password"
                ? "current-password"
                : field === "email"
                  ? "email"
                  : field === "code"
                    ? "one-time-code"
                    : "off"
            }
            {...(field === "code"
              ? { pattern: "[0-9]{6}", inputMode: "numeric" as const }
              : {})}
          />
        </label>
      ))}
      <ErrorNotice error={error} />
      <button type="submit" disabled={busy}>
        {busy ? "Working…" : label}
      </button>
      {done && !onDone && !onResult && <p role="status">Request accepted.</p>}
    </form>
  );
}
