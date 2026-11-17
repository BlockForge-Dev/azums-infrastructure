import { useState } from "react";
import { Link } from "@tanstack/react-router";
import {
  ArrowRight,
  ArrowUpRight,
  Check,
  ChevronRight,
  Code2,
  Fingerprint,
  GitBranch,
  Layers3,
  LockKeyhole,
  ShieldCheck,
  Wallet,
} from "lucide-react";
import { PublicHeader, PublicFooter } from "../azums/public-chrome";
import {
  pilotEmail,
  pilotHref,
  pilotMailto,
  websiteOnly,
} from "@/lib/public-site";

const routes = [
  { asset: "USDC", chain: "Solana", key: "USDC_SOL", crosschain: true },
  { asset: "USDT", chain: "Solana", key: "USDT_SOL", crosschain: false },
  { asset: "USDC", chain: "Base", key: "USDC_BASE", crosschain: true },
] as const;
export function LandingPage() {
  const [selected, setSelected] = useState(0);
  const route = routes[selected]!;
  return (
    <div className="marketing-page">
      <a href="#main" className="marketing-skip">
        Skip to content
      </a>
      <PublicHeader />
      <main id="main">
        <section className="marketing-hero marketing-container">
          <div className="marketing-intro">
            <span className="marketing-kicker">
              <span />
              For fintechs & payment teams
            </span>
            <h1>
              Stablecoin infrastructure
              <br />
              <em>your business controls.</em>
            </h1>
            <p>
              One integration for collections, payment workflows and payouts.
              Keep customer signing authority, make approvals explicit, and give
              your team a clear view of every outcome.
            </p>
            <div className="marketing-actions">
              <a href={pilotHref} className="marketing-primary">
                Discuss a private pilot <ArrowUpRight size={16} />
              </a>
              <Link to="/docs" className="marketing-secondary">
                Explore the API <ArrowRight size={15} />
              </Link>
            </div>
            <p className="marketing-availability">
              Account access available - Financial product integration in
              progress
            </p>
          </div>
          <div
            className="marketing-workflow"
            aria-label="Illustrative Azums payment workflow"
          >
            <div className="workflow-top">
              <span>
                <Layers3 size={15} /> Your payment workflow
              </span>
              <span className="workflow-label">Illustration</span>
            </div>
            <div className="workflow-asset">
              <div className="marketing-token">
                {route.asset === "USDT" ? "₮" : "$"}
              </div>
              <div>
                <strong>{route.asset}</strong>
                <span>on {route.chain}</span>
              </div>
              <span className="workflow-network">{route.chain}</span>
            </div>
            <ol className="workflow-steps">
              <li>
                <span className="workflow-step-icon">
                  <GitBranch size={17} />
                </span>
                <div>
                  <strong>Admit the request</strong>
                  <p>Retain one original payment identity.</p>
                </div>
                <Check size={14} />
              </li>
              <li>
                <span className="workflow-step-icon">
                  <ShieldCheck size={17} />
                </span>
                <div>
                  <strong>Check the policy</strong>
                  <p>Apply tenant permissions and limits.</p>
                </div>
                <Check size={14} />
              </li>
              <li>
                <span className="workflow-step-icon">
                  <Fingerprint size={17} />
                </span>
                <div>
                  <strong>Customer authorizes</strong>
                  <p>Signing stays at the customer boundary.</p>
                </div>
                <span className="workflow-waiting">Approval needed</span>
              </li>
              <li>
                <span className="workflow-step-icon">
                  <Layers3 size={17} />
                </span>
                <div>
                  <strong>Retain the evidence</strong>
                  <p>Keep pending and unknown results visible.</p>
                </div>
              </li>
            </ol>
            <div className="workflow-bottom">
              <LockKeyhole size={13} /> No customer private keys in the Azums
              frontend.
            </div>
          </div>
        </section>
        <div className="marketing-route-strip">
          <div className="marketing-container">
            <span>Built around the routes you need</span>
            <strong>Solana · USDC + USDT</strong>
            <span className="marketing-divider" />
            <strong>Base · USDC</strong>
            <span className="marketing-divider" />
            <strong>USDC cross-chain workflow</strong>
          </div>
        </div>
        <section className="marketing-container marketing-section" id="product">
          <div className="marketing-section-heading">
            <span className="marketing-kicker">
              Less stitching. More clarity.
            </span>
            <h2>
              Build your product.
              <br />
              Keep the payment workflow coherent.
            </h2>
            <p>
              Bringing stablecoins into a business means connecting more than a
              wallet. Azums brings the operational pieces into one
              customer-controlled workspace.
            </p>
          </div>
          <div className="marketing-pillars">
            <article>
              <Wallet size={25} />
              <span>01 / COLLECT</span>
              <h3>Give incoming payments a purpose.</h3>
              <p>
                Connect customer wallet provisioning, collection registrations
                and payment orders. Keep asset identity, expiry and payment
                status together.
              </p>
              <a href="#routes">
                See supported routes <ChevronRight size={14} />
              </a>
            </article>
            <article>
              <ShieldCheck size={25} />
              <span>02 / CONTROL</span>
              <h3>Make authority explicit.</h3>
              <p>
                Separate request creation, policy checks, approval and customer
                signing. Give each teammate the permissions their role actually
                needs.
              </p>
              <Link to="/docs">
                Read the API contracts <ChevronRight size={14} />
              </Link>
            </article>
            <article>
              <GitBranch size={25} />
              <span>03 / OPERATE</span>
              <h3>Know what needs attention.</h3>
              <p>
                Inspect original attempts, retained events and recovery cases.
                An uncertain result stays uncertain until the backend has
                evidence.
              </p>
              {!websiteOnly ? (
                <Link to="/app">
                  Open the console <ChevronRight size={14} />
                </Link>
              ) : (
                <a href={pilotHref}>
                  Discuss integration <ChevronRight size={14} />
                </a>
              )}
            </article>
          </div>
        </section>
        <section className="marketing-routes-section" id="routes">
          <div className="marketing-container marketing-routes-grid">
            <div>
              <span className="marketing-kicker">
                Know the route before you build
              </span>
              <h2>
                Two networks.
                <br />
                Clear asset boundaries.
              </h2>
              <p>
                Explore the planned asset routes. Asset and network identities
                stay explicit throughout each workflow.
              </p>
              <div
                className="marketing-route-tabs"
                role="tablist"
                aria-label="Stablecoin route"
              >
                {routes.map((r, i) => (
                  <button
                    key={r.key}
                    role="tab"
                    id={`route-tab-${r.key}`}
                    aria-controls="route-details"
                    aria-selected={selected === i}
                    onClick={() => setSelected(i)}
                  >
                    {r.asset}
                    <span>{r.chain}</span>
                  </button>
                ))}
              </div>
            </div>
            <article
              className="marketing-route-detail"
              id="route-details"
              role="tabpanel"
              aria-labelledby={`route-tab-${route.key}`}
            >
              <div className="marketing-route-detail-top">
                <div className="marketing-token">
                  {route.asset === "USDT" ? "₮" : "$"}
                </div>
                <div>
                  <h3>
                    {route.chain} {route.asset}
                  </h3>
                  <p>{route.key}</p>
                </div>
                <span className="workflow-label">Planned route</span>
              </div>
              <dl>
                <div>
                  <dt>Asset</dt>
                  <dd>
                    {route.asset === "USDT"
                      ? "Official Tether-issued USDT"
                      : "Native USDC"}
                  </dd>
                </div>
                <div>
                  <dt>Precision</dt>
                  <dd>Six decimals · Exact integer units</dd>
                </div>
                <div>
                  <dt>Cross-chain</dt>
                  <dd>
                    {route.crosschain
                      ? "USDC workflows between Solana and Base"
                      : "USDT stays on Solana; no USDT CCTP route"}
                  </dd>
                </div>
                <div>
                  <dt>Current access</dt>
                  <dd>Not connected; no payment execution available</dd>
                </div>
              </dl>
              <p className="marketing-route-note">
                Unconnected services do not issue receiving addresses or payable
                QR codes. Do not send funds.
              </p>
            </article>
          </div>
        </section>
        <section className="marketing-container marketing-section marketing-developer">
          <div>
            <span className="marketing-kicker">For teams that build</span>
            <h2>
              Start with the contract.
              <br />
              See the whole workflow.
            </h2>
            <p>
              Explore the current API reference, inspect the server SDK and
              understand the authorization model before integrating.
            </p>
            <div className="marketing-actions">
              <Link to="/docs" className="marketing-primary">
                <Code2 size={17} /> Browse developer docs
              </Link>
              <a href="/openapi.json" className="marketing-secondary">
                Download OpenAPI <ArrowUpRight size={15} />
              </a>
            </div>
          </div>
          <div className="marketing-code">
            <div>
              <span />
              API structure · Illustrative request paths
            </div>
            <pre>
              <code>
                {
                  "GET  /v1/auth/me\n\nGET  /v1/organizations/{org}/wallets\nPOST /v1/organizations/{org}/payment-orders\nPOST /v1/organizations/{org}/payouts\n\n# Tenant permissions + explicit approvals\n# Exact asset amounts + original request identity"
                }
              </code>
            </pre>
            <p>Rust owns authentication, permissions and financial state.</p>
          </div>
        </section>
        <section className="marketing-container marketing-section marketing-faq">
          <div>
            <span className="marketing-kicker">A few important answers</span>
            <h2>Clarity before the first integration.</h2>
          </div>
          <div>
            {[
              [
                "Who is Azums for?",
                "Fintechs and payment businesses building stablecoin products. Azums supports business payment workflows.",
              ],
              [
                "Who controls customer signing?",
                "Customer asset signing stays with the fintech, end user or verified external non-custodial signer. The Azums frontend does not collect customer private keys.",
              ],
              [
                "Can we move real funds today?",
                "Financial providers are not connected yet. The console provides real account access. Wallet balances, receiving destinations and payment execution remain unavailable until genuine providers are integrated.",
              ],
              [
                "Does USDT work on Base or through CCTP?",
                "No. The current scope is official USDT on Solana, native USDC on Solana and Base, and USDC-only cross-chain workflows.",
              ],
            ].map(([question, answer]) => (
              <details key={question}>
                <summary>{question}</summary>
                <p>{answer}</p>
              </details>
            ))}
          </div>
        </section>
        <section className="marketing-contact marketing-container" id="contact">
          <span className="marketing-kicker">Build the next step with us</span>
          <h2>Bring us your payment workflow.</h2>
          <p>
            Tell us what you are building, which routes you need, and where your
            current integration gets difficult.
          </p>
          {pilotEmail ? (
            <>
              <a href={pilotHref} className="marketing-primary">
                Discuss a private pilot <ArrowUpRight size={16} />
              </a>
              <a className="marketing-contact-email" href={pilotMailto}>
                {pilotEmail}
              </a>
            </>
          ) : (
            <>
              <p className="marketing-contact-pending">
                Pilot enquiries will open here once our team mailbox is
                connected.
              </p>
              <Link to="/docs" className="marketing-secondary">
                Explore the documentation <ArrowRight size={15} />
              </Link>
            </>
          )}
        </section>
      </main>
      <PublicFooter />
    </div>
  );
}
