import { useState, type FormEvent } from "react";
import { useQuery } from "@tanstack/react-query";
import { nativeCall } from "@/api/native-financial";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { EmptyState, PanelHeading } from "./design-primitives";
import { ErrorNotice, useSession } from "./session";
import { SecretControls } from "./mfa-secrets";

export function NativeWebhooks() {
  const { org, session, pending } = useSession();
  const [open, setOpen] = useState(false),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>();
  const [secret, setSecret] = useState<string>();
  const canRead = org.permissions.includes("webhooks:read"),
    canWrite = org.permissions.includes("webhooks:write");
  const hooks = useQuery({
    queryKey: [session.user.id, org.environment, org.id, "native-webhooks"],
    enabled: canRead,
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_webhooks",
        { org: org.id },
        { signal },
      ),
    retry: false,
    refetchInterval: 15000,
  });
  async function create(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    setBusy(true);
    setError(undefined);
    const form = e.currentTarget;
    try {
      const url = String(new FormData(form).get("url"));
      const value = await nativeCall(
        "post_v1_organizations_org_native_webhooks",
        { org: org.id },
        { body: { url } },
      );
      setSecret(value.secret);
      form.reset();
      await hooks.refetch();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  }
  async function action(id: string, replay: boolean) {
    setBusy(true);
    setError(undefined);
    try {
      if (replay) {
        const fp = await pending.fingerprint(
            org.id,
            "webhook-replay",
            { id },
            {},
          ),
          key = pending.original(fp) ?? crypto.randomUUID();
        pending.retain(fp, key);
        await nativeCall(
          "post_v1_organizations_org_native_webhooks_id_replay",
          { org: org.id, id },
          { body: {}, key },
        );
      } else
        await nativeCall(
          "post_v1_organizations_org_native_webhooks_id_disable",
          { org: org.id, id },
          { body: {} },
        );
      await hooks.refetch();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  }
  if (!canRead) return null;
  return (
    <section className="panel">
      <PanelHeading
        title="Financial webhooks"
        description="Signed events with durable delivery history. Deduplicate by event ID in your backend."
        action={
          canWrite && (
            <Button
              variant="outline"
              onClick={() => {
                setError(undefined);
                setSecret(undefined);
                setOpen(true);
              }}
            >
              Add endpoint
            </Button>
          )
        }
      />
      <ErrorNotice error={error ?? hooks.error} />
      {hooks.isPending ? (
        <p role="status">Loading webhooks...</p>
      ) : !hooks.data?.endpoints.length ? (
        <EmptyState
          title="No webhook endpoints"
          description="Register an approved HTTPS endpoint to receive future financial events. Existing events are not silently backfilled."
        />
      ) : (
        <div className="table-scroll">
          <table className="data-table">
            <thead>
              <tr>
                <th>Endpoint</th>
                <th>Status</th>
                <th>Pending</th>
                <th>Delivered</th>
                <th>Needs review</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {hooks.data.endpoints.map((e) => (
                <tr key={e.id}>
                  <td className="max-w-64 break-all">{e.url}</td>
                  <td>{e.active ? "Active" : "Disabled"}</td>
                  <td>{e.pending}</td>
                  <td>{e.delivered}</td>
                  <td>{e.needs_review}</td>
                  <td>
                    {canWrite && e.active && (
                      <Button
                        variant="outline"
                        size="sm"
                        disabled={busy}
                        onClick={() => void action(e.id, false)}
                      >
                        Disable
                      </Button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {!!hooks.data?.deliveries.length && (
        <>
          <h3 className="p-4">Delivery history</h3>
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Original event</th>
                  <th>Delivery</th>
                  <th>Attempts</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {hooks.data.deliveries.map((d) => (
                  <tr key={d.id}>
                    <td className="font-mono text-xs">{d.event_id}</td>
                    <td>
                      {d.state === "needs_review"
                        ? "Dead letter ? review required"
                        : d.state.replaceAll("_", " ")}
                    </td>
                    <td>
                      <details>
                        <summary>{d.attempts} attempts</summary>
                        <ol className="grid gap-2 py-2 text-xs">
                          {d.history.map((a) => (
                            <li key={`${a.ordinal}-${a.phase}`}>
                              Attempt {a.ordinal}:{" "}
                              {a.phase === "started"
                                ? "Dispatch reserved"
                                : a.result.replaceAll("_", " ")}
                              {a.http_status !== null
                                ? ` (HTTP ${a.http_status})`
                                : ""}{" "}
                              ? {new Date(a.recorded_at).toLocaleString()}
                            </li>
                          ))}
                        </ol>
                      </details>
                    </td>
                    <td>
                      {canWrite &&
                        ["needs_review", "delivered"].includes(d.state) && (
                          <Button
                            variant="outline"
                            size="sm"
                            disabled={busy}
                            onClick={() => void action(d.id, true)}
                          >
                            Redeliver original event
                          </Button>
                        )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
      <Dialog
        open={open}
        onOpenChange={(value) => {
          setOpen(value);
          if (!value) setSecret(undefined);
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Add webhook endpoint</DialogTitle>
            <DialogDescription>
              Only approved public HTTPS hosts are accepted. Signing secrets are
              shown once and belong on your server.
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error} />
          {secret ? (
            <>
              <SecretControls
                value={secret}
                label="Webhook signing secret"
                filename="azums-webhook-secret.txt"
                description="Store privately on your backend. Azums cannot show this secret again."
                downloadContents={secret}
              />
              <Button
                onClick={() => {
                  setSecret(undefined);
                  setOpen(false);
                }}
              >
                I have saved the secret
              </Button>
            </>
          ) : !hooks.data?.approved_hosts.length ? (
            <p>
              No destination host is approved yet. Contact support@getazums.com
              with your HTTPS endpoint.
            </p>
          ) : (
            <form onSubmit={(e) => void create(e)} className="grid gap-4">
              <label>
                HTTPS endpoint URL
                <input
                  type="url"
                  name="url"
                  required
                  placeholder={`https://${hooks.data.approved_hosts[0]}/events`}
                />
              </label>
              <Button type="submit" disabled={busy}>
                Register and show signing secret
              </Button>
            </form>
          )}
        </DialogContent>
      </Dialog>
    </section>
  );
}
