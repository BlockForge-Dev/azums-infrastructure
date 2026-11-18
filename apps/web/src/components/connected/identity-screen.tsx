import { useQuery } from "@tanstack/react-query";
import { z } from "zod";
import {
  KeyRound,
  Users,
  ShieldCheck,
  Code2,
  Plus,
  Webhook,
  ArrowUpRight,
  CircleHelp,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { call } from "@/api/client";
import { useSession, ErrorNotice } from "./session";
import {
  PageHeader,
  MetricCard,
  PanelHeading,
  EmptyState,
  EmptyTable,
} from "./design-primitives";

const membersSchema = z.object({
  members: z.array(
    z.object({
      user_id: z.string().uuid(),
      email: z.string(),
      display_name: z.string(),
      role: z.string(),
      active: z.boolean(),
    }),
  ),
});
const keysSchema = z.object({
  keys: z.array(
    z.object({
      id: z.string().uuid(),
      name: z.string(),
      prefix: z.string(),
      scopes: z.array(z.string()),
      expires_at: z.string(),
      revoked_at: z.string().nullable(),
    }),
  ),
});
export function IdentityScreen({ name }: { name: "team" | "developers" }) {
  const { org, session } = useSession();
  const team = name === "team";
  const allowed = org.permissions.includes(team ? "members:read" : "keys:read");
  const members = useQuery({
    queryKey: [session.user.id, org.environment, org.id, "members"],
    queryFn: async ({ signal }) =>
      membersSchema.parse(
        await call("get_v1_organizations_org_members", {
          params: { org: org.id },
          signal,
        }),
      ),
    enabled: team && allowed,
    retry: false,
  });
  const keys = useQuery({
    queryKey: [session.user.id, org.environment, org.id, "keys"],
    queryFn: async ({ signal }) =>
      keysSchema.parse(
        await call("get_v1_organizations_org_keys", {
          params: { org: org.id },
          signal,
        }),
      ),
    enabled: !team && allowed,
    retry: false,
  });
  const now = Date.now();
  const activeKeys = keys.data?.keys.filter(
    (k) => !k.revoked_at && Date.parse(k.expires_at) > now,
  ).length;
  return (
    <>
      <PageHeader
        eyebrow="ORGANIZATION"
        title={team ? "Team" : "Developers"}
        description={
          team
            ? "The people, roles and permissions behind your workspace."
            : "API keys, webhook endpoints and recent API requests."
        }
        actions={
          team ? (
            <Button
              disabled
              title="Invitations require an active plan with team management"
            >
              <Plus />
              Invite member
            </Button>
          ) : (
            <>
              <Button variant="outline" asChild>
                <a href="/docs">
                  API docs
                  <ArrowUpRight />
                </a>
              </Button>
              <Button
                disabled
                title="Issuing an API key requires an active plan with API access"
              >
                <Plus />
                Create API key
              </Button>
            </>
          )
        }
      />
      <div className="metrics-grid">
        {team ? (
          <>
            <MetricCard
              label="Team members"
              value={
                members.data
                  ? String(members.data.members.filter((m) => m.active).length)
                  : "—"
              }
              icon={<Users />}
              footnote="Active workspace memberships"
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
                  : "—"
              }
              icon={<ShieldCheck />}
              footnote="Organization ownership"
            />
            <MetricCard
              label="Available seats"
              icon={<Users />}
              footnote="Plan allowance not connected"
            />
            <MetricCard
              label="Pending invitations"
              icon={<CircleHelp />}
              footnote="Invitation count unavailable"
            />
          </>
        ) : (
          <>
            <MetricCard
              label="Active keys"
              value={activeKeys === undefined ? "—" : String(activeKeys)}
              icon={<KeyRound />}
              footnote="Unexpired, unrevoked credentials"
            />
            <MetricCard
              label="Webhook endpoints"
              icon={<Webhook />}
              footnote="Webhook service not connected"
            />
            <MetricCard
              label="Requests (24h)"
              icon={<Code2 />}
              footnote="Request analytics not connected"
            />
            <MetricCard
              label="Recent errors"
              icon={<ShieldCheck />}
              footnote="Request analytics not connected"
            />
          </>
        )}
      </div>
      <ErrorNotice error={team ? members.error : keys.error} />
      <section className="panel">
        <PanelHeading
          title={team ? "Workspace members" : "API keys"}
          description={
            team
              ? "Access is controlled by each member's assigned role"
              : "Credentials are scoped to this workspace and environment"
          }
        />
        {!allowed ? (
          <EmptyState
            title="Access restricted"
            description="Your current role cannot view this resource."
          />
        ) : team ? (
          members.isPending ? (
            <EmptyState
              title="Loading team members"
              description="Retrieving your workspace memberships."
            />
          ) : (
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    {["Member", "Email", "Role", "Status"].map((c) => (
                      <th key={c}>{c}</th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {members.data?.members.map((m) => (
                    <tr key={m.user_id}>
                      <td>
                        <div className="table-identity">
                          <span className="workspace-avatar">
                            {m.display_name[0]}
                          </span>
                          <strong>{m.display_name}</strong>
                        </div>
                      </td>
                      <td>{m.email}</td>
                      <td>{m.role}</td>
                      <td>
                        <span
                          className={`status-badge ${m.active ? "status-good" : "status-warning"}`}
                        >
                          {m.active ? "Active" : "Inactive"}
                        </span>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )
        ) : keys.isPending ? (
          <EmptyState
            title="Loading API keys"
            description="Retrieving your scoped credential records."
          />
        ) : keys.data?.keys.length ? (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  {["Key", "Scope", "Status", "Expires"].map((c) => (
                    <th key={c}>{c}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {keys.data.keys.map((k) => (
                  <tr key={k.id}>
                    <td>
                      <strong>{k.name}</strong>
                      <span className="table-subtitle">{k.prefix}…</span>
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
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <EmptyState
            title="Build your first integration"
            description="Your workspace's API credentials will appear here. Creating keys requires a plan with API access."
            icon={<Code2 size={25} />}
          />
        )}
      </section>
      {!team && (
        <>
          <section className="panel product-secondary">
            <PanelHeading
              title="Webhook endpoints"
              description="Events delivered to your application"
            />
            <EmptyState
              title="Keep your systems in sync"
              description="Webhook management is not connected yet."
              icon={<Webhook size={25} />}
            />
          </section>
          <section>
            <div className="section-heading">
              <div>
                <h2>Recent API requests</h2>
              </div>
            </div>
            <div className="panel">
              <EmptyTable
                columns={["Request", "Status", "Latency", "Time"]}
                title="Request analytics will appear here"
                description="The request analytics service is not connected yet."
              />
            </div>
          </section>
        </>
      )}
    </>
  );
}
