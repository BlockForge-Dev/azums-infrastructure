import { RealScreen } from "./real-screen";
import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  RefreshCw,
  Plus,
  ShieldCheck,
  Wallet,
  ArrowUpRight,
} from "lucide-react";
import { ApiError, callOperation } from "@/api/client";
import { contract, resolve, validate, type Schema } from "@/api/contract";
import { formatUnits, formatUsdMinor, parseUnits } from "@/api/amounts";
import { z } from "zod";
import type { OperationId } from "@/api/generated";
import {
  canUse,
  modules,
  operationsFor,
  primaryOperation,
  tenantRoot,
  type ModuleName,
} from "./modules";
import { ActionForm, ErrorNotice, useSession } from "./session";

function human(value: string) {
  return value.replaceAll("_", " ");
}
function sample(schema: Schema): unknown {
  schema = resolve(schema);
  if ("const" in schema) return schema.const;
  if ("default" in schema) return schema.default;
  if (
    schema.type === "null" ||
    (Array.isArray(schema.type) && schema.type.includes("null"))
  )
    return null;
  if (schema.enum) return schema.enum[0];
  if (schema.type === "object" || schema.properties)
    return Object.fromEntries(
      (schema.required ?? []).map((k) => [
        k,
        sample(schema.properties?.[k] ?? {}),
      ]),
    );
  if (schema.type === "array") return [];
  if (schema.type === "boolean") return false;
  if (schema.type === "integer" || schema.type === "number")
    return schema.minimum ?? 0;
  return "";
}
function valueText(
  value: unknown,
  key = "",
  record?: Record<string, unknown>,
): string {
  if (value === null || value === undefined) return "Unavailable";
  if (typeof value === "boolean") return value ? "Yes" : "No";
  if (
    typeof value === "string" &&
    /_minor$/.test(key) &&
    /^(0|[1-9][0-9]*)$/.test(value)
  )
    return formatUsdMinor(value);
  if (
    typeof value === "string" &&
    /^(amount|allocated|received|paid)_raw$/.test(key) &&
    typeof record?.["decimals"] === "number"
  )
    return `${formatUnits(value, record["decimals"])} ${record["symbol"] ?? record["asset_id"] ?? ""}`;
  if (Array.isArray(value)) return `${value.length} records`;
  if (typeof value === "object") return "View details";
  return String(value);
}
export function DataView({ data }: { data: unknown }) {
  if (!data || typeof data !== "object")
    return <p className="empty-state">No data returned.</p>;
  const object = data as Record<string, unknown>;
  const arrays = Object.entries(object).filter(([, v]) => Array.isArray(v));
  return (
    <div className="connected-data">
      {arrays.map(([key, values]) => (
        <section className="panel" key={key}>
          <header className="panel-heading">
            <h2>{human(key)}</h2>
            <span>{(values as unknown[]).length} returned</span>
          </header>
          {!(values as unknown[]).length ? (
            <p className="empty-state">
              No {human(key)} returned for this organization.
            </p>
          ) : (
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Record</th>
                    <th>State / details</th>
                    <th>Inspect</th>
                  </tr>
                </thead>
                <tbody>
                  {(values as unknown[]).map((value, i) => {
                    const row =
                      typeof value === "object" && value !== null
                        ? (value as Record<string, unknown>)
                        : { value };
                    const title =
                      row["customer_reference"] ??
                      row["name"] ??
                      row["title"] ??
                      row["id"] ??
                      `Record ${i + 1}`;
                    const status = row["state"] ?? row["status"];
                    return (
                      <tr key={String(row["id"] ?? i)}>
                        <td>
                          <strong>{String(title)}</strong>
                          <small className="record-id">
                            {String(row["id"] ?? "")}
                          </small>
                        </td>
                        <td>
                          {status !== undefined ? (
                            <span
                              className={`status-badge ${String(status).includes("unknown") ? "status-warning" : "status-pending"}`}
                            >
                              {String(status)}
                            </span>
                          ) : (
                            Object.entries(row)
                              .slice(0, 3)
                              .map(([k, v]) => (
                                <div key={k}>
                                  {human(k)}: {valueText(v, k, row)}
                                </div>
                              ))
                          )}
                        </td>
                        <td>
                          <details>
                            <summary>Details</summary>
                            <RecordDetails value={row} />
                          </details>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </section>
      ))}
      {Object.entries(object).filter(
        ([k, v]) =>
          !Array.isArray(v) && !["request_id", "api_version"].includes(k),
      ).length > 0 && (
        <section className="panel">
          <div className="panel-heading">
            <h2>Backend details</h2>
          </div>
          <RecordDetails
            value={Object.fromEntries(
              Object.entries(object).filter(
                ([k, v]) =>
                  !Array.isArray(v) &&
                  !["request_id", "api_version"].includes(k),
              ),
            )}
          />
        </section>
      )}
      <p className="detail-note">
        Only returned records are shown; capped lists are not platform-wide
        totals. Raw amounts retain their backend units.
      </p>
    </div>
  );
}
function RecordDetails({ value }: { value: Record<string, unknown> }) {
  return (
    <dl className="record-details">
      {Object.entries(value).map(([k, v]) => (
        <div key={k}>
          <dt>{human(k)}</dt>
          <dd>
            {typeof v === "object" && v !== null ? (
              <pre>{JSON.stringify(v, null, 2)}</pre>
            ) : (
              valueText(v, k, value)
            )}
            {k === "checkout_path" &&
              typeof v === "string" &&
              /^\/checkout\/[a-f0-9]{64}$/.test(v) && (
                <a href={v} target="_blank" rel="noreferrer">
                  Open checkout
                </a>
              )}
            {k === "document" &&
              typeof v === "string" &&
              typeof value["document_sha256"] === "string" && (
                <OriginalDownload
                  document={v}
                  digest={value["document_sha256"]}
                />
              )}
          </dd>
        </div>
      ))}
    </dl>
  );
}
function OriginalDownload({
  document,
  digest,
}: {
  document: string;
  digest: string;
}) {
  const [error, setError] = useState<unknown>(null);
  return (
    <>
      <button
        className="text-button"
        onClick={async () => {
          try {
            const bytes = new TextEncoder().encode(document);
            const actual = Array.from(
              new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
              (b) => b.toString(16).padStart(2, "0"),
            ).join("");
            if (actual !== digest)
              throw new Error(
                "Original document digest does not match. Download stopped.",
              );
            const url = URL.createObjectURL(
              new Blob([bytes], { type: "application/octet-stream" }),
            );
            const anchor = window.document.createElement("a");
            anchor.href = url;
            anchor.download = "azums-original-document.txt";
            anchor.click();
            setTimeout(() => URL.revokeObjectURL(url), 1000);
          } catch {
            setError(
              new Error("Unable to verify and download the original document."),
            );
          }
        }}
      >
        Download verified original bytes
      </button>
      <ErrorNotice error={error} />
    </>
  );
}

export function ModuleScreen({ name }: { name: ModuleName }) {
  const { org } = useSession();
  return org.environment === "sandbox" ? (
    <FixtureScreen name={name} />
  ) : (
    <div className="real-screen">
      <RealScreen name={name} />
    </div>
  );
}
function FixtureScreen({ name }: { name: ModuleName }) {
  const { org, session, expired, refresh } = useSession();
  const config = modules[name];
  const available = operationsFor(name);
  const primary = primaryOperation(name);
  const reads = available.filter(
    ([, op]) =>
      op.method === "GET" &&
      op.parameters.filter((p) => p.in === "path").length === 1,
  );
  const [read, setRead] = useState<OperationId>(primary);
  const [action, setAction] = useState<OperationId | "">("");
  const query = useQuery({
    queryKey: [session.user.id, "sandbox", org.id, read, contract.sha256],
    queryFn: ({ signal }) =>
      callOperation(read, { params: { org: org.id }, signal }),
    retry: false,
    refetchOnWindowFocus: false,
    enabled: canUse(contract.operations[read], org),
  });
  useEffect(() => {
    if (query.error instanceof ApiError && query.error.status === 401)
      expired();
  }, [query.error, expired]);
  const mutationOps = available.filter(
    ([, op]) =>
      op.method !== "GET" && !/\/registry\/(resolve|convert)$/.test(op.path),
  );
  return (
    <>
      <div className="page-heading">
        <div>
          <div className="eyebrow">{config.group}</div>
          <h1>{config.title}</h1>
          <p>{config.description}</p>
        </div>
        <div className="page-actions">
          <button
            className="secondary-button"
            disabled={query.isFetching}
            onClick={() => void query.refetch()}
          >
            <RefreshCw size={14} />
            Refresh
          </button>
          {mutationOps.some(([, op]) => canUse(op, org)) && (
            <button
              onClick={() =>
                setAction(mutationOps.find(([, op]) => canUse(op, org))![0])
              }
            >
              <Plus size={15} />
              New action
            </button>
          )}
        </div>
      </div>
      {config.unavailable && (
        <div className="connected-notice">
          <ShieldCheck size={17} />
          <p>{config.unavailable}</p>
        </div>
      )}
      {name === "team" && (
        <section className="panel p-5 mb-5">
          <details>
            <summary>Create another workspace</summary>
            <ActionForm
              operation="post_v1_organizations"
              fields={["name"]}
              onDone={refresh}
            />
          </details>
          <details>
            <summary>Accept an invitation</summary>
            <ActionForm
              operation="post_v1_invitations_accept"
              fields={["token"]}
              onDone={refresh}
            />
          </details>
        </section>
      )}
      {name === "overview" && (
        <div className="metrics-grid">
          {[
            [
              "Available balance",
              "Unavailable",
              "No authoritative balance feed",
              Wallet,
            ],
            [
              "Live execution",
              "Disabled",
              "Backend financial controls preserved",
              ShieldCheck,
            ],
            [
              "Environment",
              "Sandbox",
              "USDC / USDT Solana · USDC Base",
              ArrowUpRight,
            ],
          ].map(([label, value, note, Icon]) => {
            const Glyph = Icon as typeof Wallet;
            return (
              <article className="metric-card" key={String(label)}>
                <div className="metric-label">
                  {String(label)}
                  <Glyph size={16} />
                </div>
                <div className="metric-value">{String(value)}</div>
                <div className="metric-bottom">{String(note)}</div>
              </article>
            );
          })}
        </div>
      )}
      <div className="connected-toolbar">
        <label>
          View
          <select
            aria-label="Resource view"
            value={read}
            onChange={(e) => setRead(e.target.value as OperationId)}
          >
            {reads.map(([id, op]) => (
              <option key={id} value={id}>
                {op.path.slice(tenantRoot.length)}
              </option>
            ))}
          </select>
        </label>
        <label>
          Inspect or act
          <select
            aria-label="Backend operation"
            value={action}
            onChange={(e) => setAction(e.target.value as OperationId)}
          >
            <option value="">Choose an operation…</option>
            {available
              .filter(([id]) => !reads.some(([r]) => r === id))
              .map(([id, op]) => (
                <option key={id} value={id} disabled={!canUse(op, org)}>
                  {op.method} {op.path.slice(tenantRoot.length)}
                </option>
              ))}
          </select>
        </label>
      </div>
      {action && (
        <OperationForm
          key={`${org.id}:${action}`}
          operation={action}
          onClose={() => setAction("")}
          onDone={() => void query.refetch()}
        />
      )}
      {!canUse(contract.operations[read], org) ? (
        <p className="connected-alert">
          Your role cannot access this resource.
        </p>
      ) : query.isPending ? (
        <p className="empty-state" role="status">
          Loading {config.title.toLowerCase()}…
        </p>
      ) : query.error ? (
        <ErrorNotice error={query.error} />
      ) : (
        <DataView data={query.data} />
      )}
    </>
  );
}

function Field({
  name,
  schema,
  required,
  value,
  change,
}: {
  name: string;
  schema: Schema;
  required: boolean;
  value: unknown;
  change: (v: unknown) => void;
}) {
  schema = resolve(schema);
  if ("const" in schema || schema.type === "null")
    return (
      <label>
        {human(name)}
        <output>{String(schema.const ?? null)}</output>
      </label>
    );
  if (Array.isArray(schema.type) && schema.type.includes("null"))
    return (
      <label>
        {human(name)}
        <select
          aria-label={`${name} availability`}
          value={value === null || value === undefined ? "none" : "value"}
          onChange={(e) => change(e.target.value === "none" ? null : "")}
        >
          <option value="none">None (null)</option>
          <option value="value">Specify value</option>
        </select>
        {value !== null && value !== undefined && (
          <input
            aria-label={name}
            value={String(value)}
            onChange={(e) => change(e.target.value)}
          />
        )}
      </label>
    );
  const complex =
    schema.type === "object" ||
    schema.type === "array" ||
    schema.oneOf ||
    schema.anyOf ||
    schema.allOf;
  return (
    <label>
      {human(name)}
      {required ? " *" : " (optional)"}
      {schema.description && <small>{schema.description}</small>}
      {schema.enum ? (
        <select
          aria-label={name}
          value={String(value ?? "")}
          onChange={(e) => change(e.target.value)}
        >
          {!required && <option value="">Omit</option>}
          {schema.enum.map((v) => (
            <option key={String(v)} value={String(v)}>
              {String(v)}
            </option>
          ))}
        </select>
      ) : schema.type === "boolean" ? (
        <select
          aria-label={name}
          value={value === undefined ? "" : String(value)}
          onChange={(e) =>
            change(
              e.target.value === "" ? undefined : e.target.value === "true",
            )
          }
        >
          {!required && <option value="">Omit</option>}
          <option value="false">No</option>
          <option value="true">Yes</option>
        </select>
      ) : complex ? (
        <textarea
          aria-label={name}
          rows={5}
          spellCheck={false}
          value={
            typeof value === "string"
              ? value
              : JSON.stringify(value ?? sample(schema), null, 2)
          }
          onChange={(e) => change(e.target.value)}
        />
      ) : (
        <input
          aria-label={name}
          required={required}
          autoComplete="off"
          value={String(value ?? "")}
          inputMode={schema.type === "integer" ? "numeric" : "text"}
          onChange={(e) =>
            change(
              schema.type === "integer" || schema.type === "number"
                ? e.target.value === ""
                  ? ""
                  : Number(e.target.value)
                : e.target.value,
            )
          }
        />
      )}
      {name.endsWith("_raw") && (
        <small>
          Exact raw integer units. Token decimals come from the registry; fee
          ceilings use native units.
        </small>
      )}
      {name.endsWith("_minor") && <small>USD minor units: 100 = $1.00.</small>}
    </label>
  );
}
function OperationForm({
  operation,
  onClose,
  onDone,
}: {
  operation: OperationId;
  onClose: () => void;
  onDone: () => void;
}) {
  const { org, expired, pending } = useSession();
  const op = contract.operations[operation];
  const schema = resolve(op.request ?? {});
  const properties = schema.properties ?? {};
  const [values, setValues] = useState<Record<string, unknown>>(() =>
    Object.fromEntries(
      Object.entries(properties)
        .filter(([k]) => schema.required?.includes(k))
        .map(([k, s]) => [k, sample(s)]),
    ),
  );
  const [params, setParams] = useState<Record<string, string>>({ org: org.id });
  const [identity] = useState(() => crypto.randomUUID().replaceAll("-", "_"));
  const [confirmed, setConfirmed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [locked, setLocked] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [result, setResult] = useState<unknown>(null);
  const mutation = op.method !== "GET";
  const can = canUse(op, org);
  const registry = useQuery({
    queryKey: [org.id, "asset-registry", contract.sha256],
    queryFn: async ({ signal }) => {
      const data = await callOperation("get__v1_organizations_org_registry", {
        params: { org: org.id },
        signal,
      });
      return z
        .object({
          registry: z.object({
            assets: z.array(
              z.object({
                asset_id: z.string(),
                asset_version: z.string(),
                decimals: z.number().int().min(0).max(36),
              }),
            ),
          }),
        })
        .parse(data).registry.assets;
    },
    enabled: "asset_id" in properties && "amount_raw" in properties,
    retry: false,
    refetchOnWindowFocus: false,
  });
  const asset = registry.data?.find(
    (a) =>
      a.asset_id === values["asset_id"] &&
      a.asset_version === values["asset_version"],
  );
  const [decimal, setDecimal] = useState("");
  return (
    <section className="panel operation-panel">
      <div className="panel-heading">
        <h2>{op.summary}</h2>
        <button className="text-button" onClick={onClose}>
          Close
        </button>
      </div>
      <p className="detail-note">{op.description}</p>
      {registry.data && (
        <div className="connected-notice">
          <div>
            <p>Use the exact asset version from the registry:</p>
            {registry.data.map((a) => (
              <button
                className="text-button"
                key={a.asset_id}
                onClick={() => {
                  setValues({
                    ...values,
                    asset_id: a.asset_id,
                    asset_version: a.asset_version,
                  });
                  setDecimal("");
                }}
              >
                {a.asset_id} · {a.decimals} decimals
              </button>
            ))}
          </div>
        </div>
      )}
      {asset && (
        <div className="connected-form">
          <label>
            Token amount (decimal)
            <input
              aria-label="Token amount decimal"
              inputMode="decimal"
              value={decimal}
              onChange={(e) => {
                const text = e.target.value;
                setDecimal(text);
                try {
                  setValues({
                    ...values,
                    amount_raw: parseUnits(text, asset.decimals),
                  });
                  setError(null);
                } catch {
                  setValues({ ...values, amount_raw: "" });
                  setError(
                    new Error(
                      `Enter an exact amount with at most ${asset.decimals} decimals.`,
                    ),
                  );
                }
              }}
            />
          </label>
          <small>
            The raw token amount below is calculated exactly. Native fee
            ceilings remain separate.
          </small>
        </div>
      )}
      <form
        className="connected-form"
        onSubmit={async (e) => {
          e.preventDefault();
          if (!can || busy || locked || (mutation && !confirmed)) return;
          setBusy(true);
          setError(null);
          let fingerprint = "";
          try {
            const body = Object.fromEntries(
              Object.entries(values)
                .filter(([, v]) => v !== undefined && v !== "")
                .map(([k, v]) => {
                  const field = resolve(properties[k] ?? {});
                  return [
                    k,
                    typeof v === "string" &&
                    (field.type === "object" ||
                      field.type === "array" ||
                      field.oneOf ||
                      field.anyOf ||
                      field.allOf)
                      ? JSON.parse(v)
                      : v,
                  ];
                }),
            );
            if (op.request) validate(op.request, body, "request");
            if (mutation) {
              fingerprint = await pending.fingerprint(
                org.id,
                operation,
                params,
                body,
              );
              const original = pending.original(fingerprint);
              if (original)
                throw new Error(
                  `An uncertain original request already exists: ${original}. Inspect its backend record before proceeding.`,
                );
            }
            const data = await callOperation(operation, {
              params: params,
              ...(op.request ? { body: body } : {}),
              idempotencyKey: identity,
            });
            setResult(data);
            if (mutation) {
              setLocked(true);
              setValues({});
              onDone();
            }
          } catch (err) {
            setError(err);
            if (err instanceof ApiError) {
              if (err.uncertain) {
                setLocked(true);
                pending.retain(fingerprint, identity);
              }
              if (err.status === 401) expired();
            }
          } finally {
            setBusy(false);
          }
        }}
      >
        {op.parameters
          .filter((p) => p.in === "path" && p.name !== "org")
          .map((p) => (
            <label key={p.name}>
              {human(p.name)} ID
              <input
                aria-label={p.name}
                autoComplete="off"
                required
                value={params[p.name] ?? ""}
                onChange={(e) =>
                  setParams({ ...params, [p.name]: e.target.value })
                }
              />
            </label>
          ))}
        {Object.entries(properties).map(([k, s]) => (
          <Field
            key={k}
            name={k}
            schema={s}
            required={schema.required?.includes(k) ?? false}
            value={values[k]}
            change={(value) => setValues({ ...values, [k]: value })}
          />
        ))}
        {mutation && (
          <label className="confirm-label">
            <input
              type="checkbox"
              checked={confirmed}
              onChange={(e) => setConfirmed(e.target.checked)}
            />
            I reviewed this fixture action, its exact units and the original
            record’s revision.
          </label>
        )}
        {mutation &&
          op.parameters.some((p) => p.name === "Idempotency-Key") && (
            <small>
              Original request identity: <code>{identity}</code>
            </small>
          )}
        <ErrorNotice error={error} />
        <button
          disabled={!can || busy || locked || (mutation && !confirmed)}
          type="submit"
        >
          {busy
            ? "Submitting…"
            : locked
              ? "Original request retained"
              : mutation
                ? "Submit fixture action"
                : "Load original record"}
        </button>
        {locked && (
          <p role="status">
            This form cannot submit again. Inspect the original record before
            starting another action.
          </p>
        )}
        {result !== null && (
          <>
            <p className="connected-notice">
              Backend response received. This does not establish real
              settlement.
            </p>
            <DataView data={result} />
          </>
        )}
      </form>
    </section>
  );
}
