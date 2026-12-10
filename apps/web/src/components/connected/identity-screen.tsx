import { useRef, useState, type FormEvent } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  KeyRound,
  Users,
  ShieldCheck,
  Code2,
  Plus,
  Webhook,
  RefreshCw,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import {
  identity,
  type Member,
  type KeyRecord,
  type IssuedSecret,
  type Invite,
  type KeyInput,
  type MemberChange,
} from "@/api/identity";
import { ApiError } from "@/api/client";
import { nativeCall } from "@/api/native-financial";
import { useSession, ErrorNotice } from "./session";
import {
  PageHeader,
  MetricCard,
  PanelHeading,
  EmptyState,
} from "./design-primitives";
const roles: Invite["role"][] = [
  "developer",
  "operator",
  "finance",
  "approver",
  "auditor",
  "admin",
];
const inputClass =
  "w-full rounded-lg border border-border bg-background px-3 py-2.5 text-sm";
type Action =
  | { kind: "invite" }
  | { kind: "create" }
  | { kind: "member"; member: Member }
  | { kind: "rotate" | "revoke"; key: KeyRecord };
export function IdentityScreen({ name }: { name: "team" | "developers" }) {
  const { org, session, expired } = useSession();
  const cache = useQueryClient();
  const team = name === "team";
  const root = [session.user.id, org.environment, org.id, "identity"];
  const allowed = org.permissions.includes(team ? "members:read" : "keys:read");
  const members = useQuery({
    queryKey: [...root, "members"],
    queryFn: ({ signal }) => identity.members(org.id, signal),
    enabled: team && allowed,
    retry: false,
  });
  const keys = useQuery({
    queryKey: [...root, "keys"],
    queryFn: ({ signal }) => identity.keys(org.id, signal),
    enabled: !team && allowed,
    retry: false,
  });
  const canReadWebhooks = org.permissions.includes("webhooks:read");
  const webhooks = useQuery({
    queryKey: [session.user.id, org.environment, org.id, "native-webhooks"],
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_webhooks",
        { org: org.id },
        { signal },
      ),
    enabled: !team && org.environment === "staging" && canReadWebhooks,
    retry: false,
    refetchInterval: 15000,
  });
  const access = useQuery({
    queryKey: [...root, "access"],
    queryFn: ({ signal }) => identity.access(org.id, signal),
    retry: false,
  });
  const [action, setAction] = useState<Action>();
  const [issued, setIssued] = useState<IssuedSecret>();
  const [notice, setNotice] = useState("");
  const [error, setError] = useState<unknown>();
  const [busy, setBusy] = useState(false);
  const inFlight = useRef(false);
  const [uncertain, setUncertain] = useState(false);
  const [email, setEmail] = useState("");
  const [role, setRole] = useState<Invite["role"]>("developer");
  const [memberActive, setMemberActive] = useState(true);
  const [keyName, setKeyName] = useState("");
  const [scopes, setScopes] = useState<string[]>(["organization:read"]);
  const [days, setDays] = useState(30);
  const supported = (access.data?.supported_key_scopes ?? []).filter((scope) =>
    org.permissions.includes(scope),
  );
  const now = Date.now();
  const activeKeys = keys.data?.keys.filter(
    (k) => !k.revoked_at && Date.parse(k.expires_at) > now,
  ).length;
  function open(next: Action) {
    setError(undefined);
    setUncertain(false);
    setNotice("");
    setAction(next);
    if (next.kind === "member") {
      setRole(next.member.role as Invite["role"]);
      setMemberActive(next.member.active);
    }
  }
  async function refresh() {
    await cache.invalidateQueries({ queryKey: root });
  }
  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!action || inFlight.current || uncertain) return;
    inFlight.current = true;
    setBusy(true);
    setError(undefined);
    try {
      if (action.kind === "invite") {
        await identity.invite(org.id, { email: email.trim(), role });
        setEmail("");
        setNotice(
          "Invitation queued for email delivery. The recipient must verify their account and accept it.",
        );
      } else if (action.kind === "member") {
        await identity.member(org.id, action.member.user_id, {
          role,
          active: memberActive,
        } satisfies MemberChange);
        setNotice("Workspace membership updated.");
      } else if (action.kind === "create") {
        if (org.environment !== "staging" && org.environment !== "production")
          throw Error("Select a real deployment.");
        const result = await identity.createKey(org.id, {
          name: keyName.trim(),
          scopes: scopes as KeyInput["scopes"],
          environment: org.environment,
          expires_in_seconds: days * 86400,
        });
        setIssued(result);
        setKeyName("");
      } else if (action.kind === "rotate") {
        setIssued(await identity.rotateKey(org.id, action.key.id));
      } else {
        await identity.revokeKey(org.id, action.key.id);
        setNotice("API key revoked.");
      }
      setAction(undefined);
    } catch (e) {
      setError(e);
      setUncertain(e instanceof ApiError && e.uncertain);
      if (e instanceof ApiError && e.status === 401) expired();
    } finally {
      await refresh();
      setBusy(false);
      inFlight.current = false;
    }
  }
  const canWrite = org.permissions.includes(
    team ? "members:write" : "keys:write",
  );
  return (
    <>
      <PageHeader
        eyebrow="ORGANIZATION"
        title={team ? "Team" : "Developers"}
        description={
          team
            ? "Manage your workspace members, invitations and roles."
            : "Create, rotate and revoke credentials for this workspace."
        }
        actions={
          <>
            <Button
              variant="outline"
              disabled={busy}
              onClick={() => void refresh()}
            >
              <RefreshCw />
              Refresh
            </Button>
            {!team && (
              <Button variant="outline" asChild>
                <a href="/docs">API docs</a>
              </Button>
            )}
            <Button
              disabled={
                busy ||
                !canWrite ||
                !(team
                  ? access.data?.can_invite_members
                  : access.data?.can_issue_api_keys)
              }
              onClick={() => open({ kind: team ? "invite" : "create" })}
            >
              <Plus />
              {team ? "Invite member" : "Create API key"}
            </Button>
          </>
        }
      />
      {access.data?.access_mode === "developer_free" && (
        <p className="mb-5 text-sm text-muted-foreground">
          Developer access is active for this staging workspace. Testnet API
          credentials and {access.data.team_seats} team seats are included.
        </p>
      )}
      {access.data?.access_mode === "payment_required" && (
        <p className="mb-5 text-sm text-muted-foreground">
          Your paid term or grace period has ended. Existing records remain
          accessible. Review your plan in{" "}
          <a className="text-primary underline" href="/app/billing">
            Billing
          </a>{" "}
          before creating new credentials or invitations.
        </p>
      )}
      <div className="metrics-grid">
        {team ? (
          <>
            <MetricCard
              label="Team members"
              value={
                access.data?.active_members == null
                  ? "?"
                  : String(access.data.active_members)
              }
              icon={<Users />}
              footnote="Active memberships"
            />
            <MetricCard
              label="Workspace owners"
              value={
                members.data
                  ? String(
                      members.data.members.filter(
                        (m) => m.active && m.role === "owner",
                      ).length,
                    )
                  : "?"
              }
              icon={<ShieldCheck />}
              footnote="Organization ownership"
            />
            <MetricCard
              label="Available seats"
              value={
                access.data?.team_seats != null &&
                access.data.active_members != null
                  ? String(
                      Math.max(
                        0,
                        access.data.team_seats -
                          access.data.active_members -
                          (access.data.pending_invitations ?? 0),
                      ),
                    )
                  : "?"
              }
              icon={<Users />}
              footnote="After active members and pending invitations"
            />
            <MetricCard
              label="Pending invitations"
              value={
                access.data?.pending_invitations == null
                  ? "?"
                  : String(access.data.pending_invitations)
              }
              icon={<Users />}
              footnote="Unexpired email invitations"
            />
          </>
        ) : (
          <>
            <MetricCard
              label="Active keys"
              value={activeKeys === undefined ? "?" : String(activeKeys)}
              icon={<KeyRound />}
              footnote="Unexpired, unrevoked credentials"
            />
            <MetricCard
              label="Environment"
              value={org.environment}
              icon={<ShieldCheck />}
              footnote="Keys cannot cross environments"
            />
            <MetricCard
              label="Permissions"
              value={String(supported.length)}
              icon={<Code2 />}
              footnote="Scopes available to your role"
            />
            <MetricCard
              label="Webhook endpoints"
              value={
                org.environment === "staging" && canReadWebhooks
                  ? webhooks.data
                    ? webhooks.data.endpoints.length.toString()
                    : webhooks.isPending
                      ? "Loading..."
                      : "Unavailable"
                  : "Restricted"
              }
              icon={<Webhook />}
              footnote={
                webhooks.data?.endpoints.length === 0
                  ? "No receiver configured. Delivery details below."
                  : "Signed delivery history below."
              }
            />
          </>
        )}
      </div>
      <ErrorNotice error={action ? undefined : error} />
      <ErrorNotice error={members.error ?? keys.error ?? access.error} />
      {notice && (
        <p role="status" className="connected-notice">
          {notice}
        </p>
      )}
      <section className="panel">
        <PanelHeading
          title={team ? "Workspace members" : "API keys"}
          description={
            team
              ? "Roles are enforced by Azums for every operation"
              : "Secrets are shown once and never stored by this interface"
          }
        />
        {!allowed ? (
          <EmptyState
            title="Access restricted"
            description="Your current role cannot view this resource."
          />
        ) : (team ? members.isPending : keys.isPending) ? (
          <EmptyState
            title="Loading workspace records"
            description="Retrieving your authorized records."
          />
        ) : team ? (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  {["Member", "Email", "Role", "Status", "Actions"].map((c) => (
                    <th key={c}>{c}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {members.data?.members.map((m) => (
                  <tr key={m.user_id}>
                    <td>
                      <strong>{m.display_name}</strong>
                    </td>
                    <td>{m.email}</td>
                    <td>{m.role}</td>
                    <td>{m.active ? "Active" : "Inactive"}</td>
                    <td>
                      {m.role !== "owner" &&
                      canWrite &&
                      (org.role === "owner" || m.role !== "admin") ? (
                        <Button
                          variant="outline"
                          size="sm"
                          onClick={() => open({ kind: "member", member: m })}
                        >
                          Manage access
                        </Button>
                      ) : m.role === "owner" ? (
                        "Owner"
                      ) : (
                        "Restricted"
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : keys.data?.keys.length ? (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  {["Key", "Scope", "Status", "Expires", "Actions"].map((c) => (
                    <th key={c}>{c}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {keys.data.keys.map((k) => (
                  <tr key={k.id}>
                    <td>
                      <strong>{k.name}</strong>
                      <span className="table-subtitle">{k.prefix}...</span>
                    </td>
                    <td>{k.scopes.join(", ")}</td>
                    <td>
                      {k.revoked_at
                        ? "Revoked"
                        : Date.parse(k.expires_at) <= now
                          ? "Expired"
                          : "Active"}
                    </td>
                    <td>{new Date(k.expires_at).toLocaleDateString()}</td>
                    <td className="space-x-2">
                      {canWrite && !k.revoked_at && (
                        <>
                          <Button
                            variant="outline"
                            size="sm"
                            disabled={busy || Date.parse(k.expires_at) <= now}
                            onClick={() => open({ kind: "rotate", key: k })}
                          >
                            Rotate
                          </Button>
                          <Button
                            variant="outline"
                            size="sm"
                            disabled={busy}
                            onClick={() => open({ kind: "revoke", key: k })}
                          >
                            Revoke
                          </Button>
                        </>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <EmptyState
            title="Build your first integration"
            description="Create a scoped API key to start using this workspace's connected endpoints."
            icon={<Code2 size={25} />}
          />
        )}
      </section>
      <Dialog
        open={!!action}
        onOpenChange={(open) => {
          if (!open && !busy) setAction(undefined);
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {action?.kind === "invite"
                ? "Invite a teammate"
                : action?.kind === "member"
                  ? "Manage member access"
                  : action?.kind === "create"
                    ? "Create API key"
                    : action?.kind === "rotate"
                      ? "Rotate API key"
                      : "Revoke API key"}
            </DialogTitle>
            <DialogDescription>
              {action?.kind === "invite"
                ? "An invitation will be sent through Azums email delivery. Staging recipients must be approved test addresses."
                : action?.kind === "member"
                  ? "Changes apply to this workspace. The owner cannot be removed here."
                  : action?.kind === "create"
                    ? "Choose only the permissions your integration needs. The secret is shown once."
                    : action?.kind === "rotate"
                      ? "The old key will stop working and a new secret will be shown once."
                      : "This key will stop authorizing requests immediately."}
            </DialogDescription>
          </DialogHeader>
          <form className="grid gap-4" onSubmit={(event) => void submit(event)}>
            <ErrorNotice error={error} />
            {action?.kind === "invite" && (
              <label className="grid gap-2 text-sm">
                Work email
                <input
                  type="email"
                  required
                  className={inputClass}
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                  disabled={busy || uncertain}
                />
              </label>
            )}
            {(action?.kind === "invite" || action?.kind === "member") && (
              <label className="grid gap-2 text-sm">
                Role
                <select
                  className={inputClass}
                  value={role}
                  onChange={(e) => setRole(e.target.value as Invite["role"])}
                  disabled={busy || uncertain}
                >
                  {roles
                    .filter((r) => r !== "admin" || org.role === "owner")
                    .map((r) => (
                      <option key={r}>{r}</option>
                    ))}
                </select>
              </label>
            )}
            {action?.kind === "member" && (
              <label className="flex gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={memberActive}
                  onChange={(e) => setMemberActive(e.target.checked)}
                  disabled={busy || uncertain}
                />
                Active membership
              </label>
            )}
            {action?.kind === "create" && (
              <>
                <label className="grid gap-2 text-sm">
                  Key name
                  <input
                    required
                    minLength={2}
                    maxLength={80}
                    className={inputClass}
                    value={keyName}
                    onChange={(e) => setKeyName(e.target.value)}
                    disabled={busy || uncertain}
                  />
                </label>
                <label className="grid gap-2 text-sm">
                  Expires in days
                  <input
                    type="number"
                    min={1}
                    max={90}
                    step={1}
                    required
                    className={inputClass}
                    value={days}
                    onChange={(e) => setDays(Number(e.target.value))}
                    disabled={busy || uncertain}
                  />
                </label>
                <fieldset className="max-h-52 overflow-y-auto rounded-lg border border-border p-3">
                  <legend className="px-1 text-sm">Permissions</legend>
                  {supported.map((scope) => (
                    <label key={scope} className="flex gap-2 py-1 text-sm">
                      <input
                        type="checkbox"
                        checked={scopes.includes(scope)}
                        disabled={busy || uncertain}
                        onChange={(e) =>
                          setScopes((s) =>
                            e.target.checked
                              ? [...s, scope]
                              : s.filter((v) => v !== scope),
                          )
                        }
                      />
                      {scope}
                    </label>
                  ))}
                </fieldset>
              </>
            )}
            {uncertain && (
              <p role="status" className="text-sm text-muted-foreground">
                The result is uncertain. Close this dialog and inspect the
                refreshed records before taking another action. A lost key
                secret cannot be recovered; revoke that key before issuing a
                replacement.
              </p>
            )}
            <Button
              type="submit"
              disabled={
                busy ||
                uncertain ||
                (action?.kind === "create" && scopes.length === 0)
              }
            >
              {busy
                ? "Saving..."
                : action?.kind === "invite"
                  ? "Send invitation"
                  : action?.kind === "member"
                    ? "Save access"
                    : action?.kind === "create"
                      ? "Create key"
                      : action?.kind === "rotate"
                        ? "Rotate key"
                        : "Revoke key"}
            </Button>
          </form>
        </DialogContent>
      </Dialog>
      <Dialog
        open={!!issued}
        onOpenChange={(open) => {
          if (!open) setIssued(undefined);
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Save your API key</DialogTitle>
            <DialogDescription>
              This secret is shown once. Store it securely before closing this
              window.
            </DialogDescription>
          </DialogHeader>
          <code
            className="break-all rounded-lg border border-border bg-muted p-4 text-sm"
            aria-label="New API key secret"
          >
            {issued?.secret}
          </code>
          <p className="text-sm text-muted-foreground">
            Environment: {issued?.environment}. Permissions:{" "}
            {issued?.scopes.join(", ")}.
          </p>
          <Button onClick={() => setIssued(undefined)}>
            I have saved my key
          </Button>
        </DialogContent>
      </Dialog>
    </>
  );
}
