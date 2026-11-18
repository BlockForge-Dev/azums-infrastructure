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
  Search,
  Bell,
  ChevronRight,
  ChevronsUpDown,
  ExternalLink,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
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
  const [error, setError] = useState<unknown>();
  const [dialog, setDialog] = useState<
    "search" | "notifications" | "help" | null
  >(null);
  const [query, setQuery] = useState("");
  const page = pathname.split("/")[2] || "overview";
  const pages = (
    Object.entries(modules) as [ModuleName, (typeof modules)[ModuleName]][]
  ).filter(([, m]) => m.title.toLowerCase().includes(query.toLowerCase()));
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
        <Link
          to="/app"
          className="brand"
          onClick={() => setMobile(false)}
          aria-label="Azums overview"
        >
          <BrandMark />
          azums<sup>®</sup>
        </Link>
        <label className="workspace-select design-workspace-select">
          <span className="workspace-avatar">{org.name.slice(0, 1)}</span>
          <span>
            <strong>{org.name}</strong>
            <small>Business workspace</small>
          </span>
          <ChevronsUpDown size={13} />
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
                        aria-current={name === page ? "page" : undefined}
                        onClick={() => setMobile(false)}
                      >
                        <Icon size={16} />
                        {m.title}
                      </Link>
                    );
                  })}
              </div>
            ),
          )}
        </nav>
        <div className="sidebar-footer">
          <Link to="/site" className="nav-item">
            <ExternalLink size={14} />
            Website
          </Link>
          <a href="/docs" className="nav-item">
            <Code2 size={14} />
            API docs
          </a>
          <Button
            variant="ghost"
            className="nav-item"
            onClick={() => setDialog("help")}
          >
            <CircleHelp size={14} />
            Help & support
            <ExternalLink className="ml-auto" size={12} />
          </Button>
          <div className="user-profile">
            <span className="user-avatar">
              {session.user.display_name
                .split(" ")
                .map((n) => n[0])
                .slice(0, 2)
                .join("")
                .toUpperCase()}
            </span>
            <span>
              <strong>{session.user.display_name}</strong>
              <small>{org.role} · MFA verified</small>
            </span>
            <Button
              variant="ghost"
              size="icon"
              aria-label="Sign out"
              onClick={() => void logout().catch(setError)}
            >
              <LogOut size={15} />
            </Button>
          </div>
        </div>
      </aside>
      <div className="workspace-main">
        <header className="topbar">
          <div className="breadcrumb">
            <Button
              variant="ghost"
              size="icon"
              className="mobile-menu"
              aria-label="Open navigation"
              aria-expanded={mobile}
              onClick={() => setMobile(!mobile)}
            >
              <Menu />
            </Button>
            <span>{org.name}</span>
            <ChevronRight size={12} />
            <strong>{modules[page as ModuleName]?.title ?? "Workspace"}</strong>
          </div>
          <div className="topbar-actions">
            <span className="environment-badge">
              <i />
              {org.environment === "staging"
                ? "Staging"
                : org.environment === "production"
                  ? "Production"
                  : "Sandbox"}
            </span>
            <span className="topbar-divider" />
            <Button
              variant="ghost"
              size="icon"
              className="icon-control"
              aria-label="Search workspace"
              onClick={() => setDialog("search")}
            >
              <Search size={16} />
            </Button>
            <Button
              variant="ghost"
              size="icon"
              className="icon-control"
              aria-label={
                dark ? "Switch to light theme" : "Switch to dark theme"
              }
              onClick={() => setDark(!dark)}
            >
              {dark ? <Sun size={16} /> : <Moon size={16} />}
            </Button>
            <Button
              variant="ghost"
              size="icon"
              className="icon-control"
              aria-label="Notifications"
              onClick={() => setDialog("notifications")}
            >
              <Bell size={16} />
            </Button>
          </div>
        </header>
        <main className="page-content">
          <ErrorNotice error={error} />
          {children}
          <footer className="page-footer">
            <span>© 2026 Azums · Your funds. Your keys. Your control.</span>
            <span className="system-status">
              <i />
              {org.environment === "staging"
                ? "Staging workspace"
                : "Azums workspace"}
            </span>
          </footer>
        </main>
      </div>
      <Dialog
        open={dialog !== null}
        onOpenChange={(open) => {
          if (!open) setDialog(null);
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {dialog === "search"
                ? "Search workspace"
                : dialog === "help"
                  ? "How can we help?"
                  : "Notifications"}
            </DialogTitle>
            <DialogDescription>
              {dialog === "search"
                ? "Find the product or workspace page you need."
                : dialog === "help"
                  ? "Get help with your Azums workspace."
                  : "Stay informed about your workspace."}
            </DialogDescription>
          </DialogHeader>
          {dialog === "search" ? (
            <>
              <div className="search-field w-full">
                <Search size={15} />
                <input
                  aria-label="Search workspace pages"
                  placeholder="Search pages…"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                />
              </div>
              <div className="design-search-results">
                {pages.map(([name, m]) => (
                  <Button variant="ghost" asChild key={name}>
                    <Link
                      to={name === "overview" ? "/app" : "/app/$module"}
                      {...(name === "overview"
                        ? {}
                        : { params: { module: name } })}
                      onClick={() => {
                        setDialog(null);
                        setQuery("");
                      }}
                    >
                      {m.title}
                      <ChevronRight size={14} />
                    </Link>
                  </Button>
                ))}
                {pages.length === 0 && <p>No matching pages.</p>}
              </div>
            </>
          ) : dialog === "help" ? (
            <div className="design-support-links">
              <a href="mailto:support@getazums.com">
                <CircleHelp size={19} />
                <span>
                  <strong>Contact support</strong>
                  <small>support@getazums.com</small>
                </span>
                <ArrowUpRight size={15} />
              </a>
              <a href="mailto:security@getazums.com">
                <ShieldCheck size={19} />
                <span>
                  <strong>Report a security concern</strong>
                  <small>security@getazums.com</small>
                </span>
                <ArrowUpRight size={15} />
              </a>
              <p>
                Never share wallet credentials, passwords or recovery phrases.
              </p>
            </div>
          ) : (
            <p className="detail-note">
              Workspace notifications are not connected yet. Check each product
              for its verified status.
            </p>
          )}
        </DialogContent>
      </Dialog>
    </div>
  );
}
