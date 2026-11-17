import { useState, type ReactNode } from "react";
import { Link, useLocation } from "@tanstack/react-router";
import {
  LayoutDashboard,
  Wallet,
  Landmark,
  ArrowDownToLine,
  ShoppingBag,
  ArrowUpRight,
  ArrowRightLeft,
  Fuel,
  ShieldCheck,
  BadgeCheck,
  RotateCcw,
  ReceiptText,
  Code2,
  Users,
  CircleHelp,
  Moon,
  Sun,
  Menu,
  LogOut,
} from "lucide-react";
import { modules, type ModuleName } from "./modules";
import { useSession, ErrorNotice } from "./session";
import { BrandMark } from "../brand";

const icons = [
  LayoutDashboard,
  Wallet,
  Landmark,
  ArrowDownToLine,
  ShoppingBag,
  ArrowUpRight,
  ArrowRightLeft,
  Fuel,
  ShieldCheck,
  BadgeCheck,
  RotateCcw,
  ReceiptText,
  Code2,
  Users,
  CircleHelp,
];
export function ConnectedShell({ children }: { children: ReactNode }) {
  const { session, org, select, logout } = useSession();
  const pathname = useLocation({ select: (l) => l.pathname });
  const [mobile, setMobile] = useState(false);
  const [dark, setDark] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const page = pathname.split("/")[2] || "overview";
  return (
    <div className={`workspace ${dark ? "dark" : ""}`}>
      {mobile && (
        <div
          className="sidebar-shade"
          onClick={() => setMobile(false)}
          aria-hidden="true"
        />
      )}
      <aside className={`sidebar ${mobile ? "open" : ""}`}>
        <Link to="/app" className="brand">
          <BrandMark />
          azums<sup>®</sup>
        </Link>
        <label className="workspace-select">
          <span className="workspace-avatar">{org.name.slice(0, 1)}</span>
          <select
            aria-label="Organization"
            value={org.id}
            onChange={(e) => select(e.target.value)}
          >
            {session.organizations.map((o) => (
              <option key={o.id} value={o.id}>
                {o.name}
              </option>
            ))}
          </select>
        </label>
        <nav className="sidebar-nav" aria-label="Main navigation">
          {["Workspace", "Payments", "Controls", "Organization"].map(
            (group) => (
              <div className="nav-group" key={group}>
                <div className="nav-heading">{group}</div>
                {(
                  Object.entries(modules) as [
                    ModuleName,
                    (typeof modules)[ModuleName],
                  ][]
                )
                  .filter(([, m]) => m.group === group)
                  .map(([name, m]) => {
                    const Icon =
                      icons[
                        (Object.keys(modules) as ModuleName[]).indexOf(name)
                      ]!;
                    return (
                      <Link
                        key={name}
                        to={name === "overview" ? "/app" : "/app/$module"}
                        activeOptions={{ exact: true }}
                        {...(name === "overview"
                          ? {}
                          : { params: { module: name } })}
                        className={`nav-item ${name === page ? "active" : ""}`}
                        onClick={() => setMobile(false)}
                      >
                        {<Icon size={16} />}
                        {m.title}
                      </Link>
                    );
                  })}
              </div>
            ),
          )}
        </nav>
        <div className="sidebar-footer">
          <a href="/docs" className="nav-item">
            <Code2 size={16} />
            API documentation
          </a>
          {org.environment === "sandbox" && (
            <a href="/legacy" className="nav-item">
              Previous interface
            </a>
          )}
          <div className="user-profile">
            <span className="user-avatar">
              {session.user.display_name.slice(0, 2).toUpperCase()}
            </span>
            <span>
              <strong>{session.user.display_name}</strong>
              <small>{org.role} · MFA verified</small>
            </span>
            <button
              aria-label="Sign out"
              className="icon-control"
              onClick={() => void logout().catch(setError)}
            >
              <LogOut size={16} />
            </button>
          </div>
        </div>
      </aside>
      <div className="workspace-main">
        <header className="topbar">
          <div className="breadcrumb">
            <button
              className="mobile-menu"
              aria-label="Open navigation"
              aria-expanded={mobile}
              onClick={() => setMobile(!mobile)}
            >
              <Menu />
            </button>
            <span>{org.name}</span>
            <span>/</span>
            <strong>{modules[page as ModuleName]?.title ?? "Workspace"}</strong>
          </div>
          <div className="topbar-actions">
            <span className="environment-badge">
              <i />
              {org.environment === "sandbox"
                ? "Sandbox - Live disabled"
                : org.environment === "staging"
                  ? "Staging"
                  : "Production"}
            </span>
            <button
              className="icon-control"
              aria-label="Toggle theme"
              onClick={() => setDark(!dark)}
            >
              {dark ? <Sun size={16} /> : <Moon size={16} />}
            </button>
          </div>
        </header>
        <main className="page-content">
          <ErrorNotice error={error} />
          {children}
          <footer className="page-footer">
            <span>© 2026 Azums · Your funds. Your keys. Your control.</span>
            <span>
              {org.environment === "sandbox"
                ? "Connected to Rust - Fixture operations only"
                : "Connected to Azums Rust API"}
            </span>
          </footer>
        </main>
      </div>
    </div>
  );
}
