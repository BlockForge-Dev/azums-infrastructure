import { useEffect, useState, type ReactNode } from "react";
import { Link } from "./lovable-router";
import { useLocation } from "./lovable-location";
import {
  LayoutDashboard,
  Wallet,
  ArrowDownToLine,
  ShoppingBag,
  ArrowUpRight,
  Landmark,
  Fuel,
  ArrowRightLeft,
  ShieldCheck,
  ShieldAlert,
  BadgeCheck,
  RotateCcw,
  ReceiptText,
  Code2,
  Users,
  ChevronsUpDown,
  ChevronRight,
  Search,
  Bell,
  Sun,
  Moon,
  Menu,
  CircleHelp,
  ExternalLink,
  X,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { BrandMark } from "../brand";
import { useQuery } from "@tanstack/react-query";
import { nativeWalletApi, walletList } from "@/api/native-wallets";
import { ErrorNotice, useSession } from "./session";
import {
  Dialog,
  DialogContent,
  DialogTitle,
  DialogDescription,
  DialogHeader,
} from "@/components/ui/dialog";

const groups = [
  {
    label: "Workspace",
    items: [
      { name: "Overview", icon: LayoutDashboard, path: "/" as const },
      { name: "Wallets", icon: Wallet, path: "/wallets" as const },
      { name: "Treasury", icon: Landmark, path: "/treasury" as const },
    ],
  },
  {
    label: "Payments",
    items: [
      {
        name: "Collections",
        icon: ArrowDownToLine,
        path: "/collections" as const,
      },
      { name: "Checkout", icon: ShoppingBag, path: "/checkout" as const },
      { name: "Payouts", icon: ArrowUpRight, path: "/payouts" as const },
      {
        name: "Cross-chain",
        icon: ArrowRightLeft,
        path: "/cross-chain" as const,
      },
    ],
  },
  {
    label: "Controls",
    items: [
      { name: "Gas sponsorship", icon: Fuel, path: "/gas" as const },
      { name: "Compliance", icon: ShieldCheck, path: "/compliance" as const },
      {
        name: "Verified outcomes",
        icon: BadgeCheck,
        path: "/outcomes" as const,
      },
      { name: "Recovery", icon: RotateCcw, path: "/recovery" as const },
    ],
  },
  {
    label: "Organization",
    items: [
      { name: "Team", icon: Users, path: "/team" as const },
      { name: "Billing", icon: ReceiptText, path: "/billing" as const },
      { name: "Developers", icon: Code2, path: "/developers" as const },
      { name: "Command Center", icon: ShieldAlert, path: "/internal" as const },
    ],
  },
];
const pages = [
  { name: "Overview", path: "/" as const },
  { name: "Wallets", path: "/wallets" as const },
  { name: "Treasury", path: "/treasury" as const },
  { name: "Collections", path: "/collections" as const },
  { name: "Checkout", path: "/checkout" as const },
  { name: "Payouts", path: "/payouts" as const },
  { name: "Cross-chain", path: "/cross-chain" as const },
  { name: "Gas sponsorship", path: "/gas" as const },
  { name: "Compliance", path: "/compliance" as const },
  { name: "Verified outcomes", path: "/outcomes" as const },
  { name: "Recovery", path: "/recovery" as const },
  { name: "Team", path: "/team" as const },
  { name: "Billing", path: "/billing" as const },
  { name: "Developers", path: "/developers" as const },
  { name: "Command Center", path: "/internal" as const },
];
const pageTitles: Record<string, string> = {
  "/": "Overview",
  "/wallets": "Wallets",
  "/treasury": "Treasury",
  "/collections": "Collections",
  "/checkout": "Checkout",
  "/payouts": "Payouts",
  "/cross-chain": "Cross-chain",
  "/gas": "Gas sponsorship",
  "/compliance": "Compliance",
  "/outcomes": "Verified outcomes",
  "/recovery": "Recovery",
  "/team": "Team",
  "/billing": "Billing",
  "/developers": "Developers",
};
export function ConnectedShell({ children }: { children: ReactNode }) {
  const { session, org, select, logout } = useSession();
  const [dark, setDark] = useState(false);
  const [error, setError] = useState<unknown>();
  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
    return () => document.documentElement.classList.remove("dark");
  }, [dark]);
  const toggleTheme = () => setDark((value) => !value);
  const walletQuery = useQuery({
    queryKey: [
      session.user.id,
      org.environment,
      org.id,
      "native-wallets",
      "wallets",
    ],
    queryFn: ({ signal }) =>
      nativeWalletApi(
        org.id,
        "wallets",
        walletList,
        undefined,
        undefined,
        signal,
      ),
    enabled: org.permissions.includes("wallets:read"),
    retry: false,
  });
  const wallets =
    walletQuery.data?.wallets.map((w) => ({
      id: w.id,
      name: w.customer_reference,
    })) ?? [];
  const environment =
    org.environment === "staging"
      ? "Staging"
      : org.environment === "production"
        ? "Production"
        : "Sandbox";
  const pathname = useLocation({ select: (location) => location.pathname });
  const [mobile, setMobile] = useState(false);
  const [popover, setPopover] = useState<
    "notifications" | "workspace" | "profile" | null
  >(null);
  const [help, setHelp] = useState(false);
  const [search, setSearch] = useState(false);
  const [query, setQuery] = useState("");
  if (/^\/(pay|site|docs)(\/|$)/.test(pathname)) return <>{children}</>;
  return (
    <div className="workspace">
      {mobile && (
        <div
          className="sidebar-shade"
          onClick={() => setMobile(false)}
          aria-hidden="true"
        />
      )}
      <aside className={`sidebar ${mobile ? "open" : ""}`}>
        <Link
          to="/"
          className="brand"
          onClick={() => setMobile(false)}
          aria-label="AZUMS overview"
        >
          <BrandMark />
          azums<sup>®</sup>
        </Link>
        <Button
          variant="ghost"
          className="workspace-select"
          onClick={() =>
            setPopover(popover === "workspace" ? null : "workspace")
          }
        >
          <span className="workspace-avatar">{org.name.slice(0, 1)}</span>
          <span>
            <strong>{org.name}</strong>
            <small>Business workspace</small>
          </span>
          <ChevronsUpDown size={13} />
        </Button>
        <nav className="sidebar-nav" aria-label="Main navigation">
          {groups.map((group) => (
            <div className="nav-group" key={group.label}>
              <div className="nav-heading">{group.label}</div>
              {group.items.map((entry) => {
                const item: {
                  name: string;
                  icon: typeof Landmark;
                  path?:
                    | "/"
                    | "/wallets"
                    | "/treasury"
                    | "/collections"
                    | "/checkout"
                    | "/payouts"
                    | "/cross-chain"
                    | "/gas"
                    | "/compliance"
                    | "/outcomes"
                    | "/recovery"
                    | "/team"
                    | "/billing"
                    | "/developers"
                    | "/internal";
                } = entry;
                const active = item.path === pathname;
                const contents = (
                  <>
                    <item.icon />
                    {item.name}
                    {item.name === "Wallets" && walletQuery.data && (
                      <span className="nav-counter">{wallets.length}</span>
                    )}
                  </>
                );
                if (item.path)
                  return (
                    <Button
                      asChild
                      variant="ghost"
                      className={`nav-item ${active ? "active" : ""}`}
                      key={item.name}
                    >
                      <Link
                        to={item.path}
                        onClick={() => setMobile(false)}
                        aria-current={active ? "page" : undefined}
                      >
                        {contents}
                      </Link>
                    </Button>
                  );
                return (
                  <Button
                    variant="ghost"
                    className="nav-item"
                    key={item.name}
                    disabled
                    title="Available after design approval"
                  >
                    {contents}
                  </Button>
                );
              })}
            </div>
          ))}
        </nav>
        <div className="sidebar-footer">
          <Link to="/site" className="nav-item">
            <ExternalLink size={14} />
            Website
          </Link>
          <Link to="/docs" className="nav-item">
            <Code2 size={14} />
            API docs
          </Link>
          <Button
            variant="ghost"
            className="nav-item"
            onClick={() => setHelp(true)}
          >
            <CircleHelp />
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
              aria-label="Account details"
              title="Account details"
              onClick={() =>
                setPopover(popover === "profile" ? null : "profile")
              }
            >
              <ChevronsUpDown size={13} />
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
              onClick={() => setMobile(true)}
            >
              <Menu />
            </Button>
            <span>Workspace</span>
            <ChevronRight size={12} />
            <strong>{pageTitles[pathname] ?? "Overview"}</strong>
          </div>
          <div className="topbar-actions">
            <span className="environment-badge">
              <i />
              {environment}
            </span>
            <span className="topbar-divider" />
            <Button
              variant="ghost"
              size="icon"
              className="icon-control"
              title="Search workspace"
              aria-label="Search workspace"
              onClick={() => setSearch(true)}
            >
              <Search size={16} />
            </Button>
            <Button
              variant="ghost"
              size="icon"
              className="icon-control"
              title={dark ? "Switch to light theme" : "Switch to dark theme"}
              aria-label={
                dark ? "Switch to light theme" : "Switch to dark theme"
              }
              onClick={toggleTheme}
            >
              {dark ? <Sun size={16} /> : <Moon size={16} />}
            </Button>
            <Button
              variant="ghost"
              size="icon"
              className="icon-control"
              title="Notifications"
              aria-label="Notifications"
              onClick={() =>
                setPopover(popover === "notifications" ? null : "notifications")
              }
            >
              <Bell size={16} />
            </Button>
          </div>
        </header>
        {popover && (
          <div className="floating-popover">
            <Button
              variant="ghost"
              size="icon"
              className="float-right"
              aria-label="Close panel"
              onClick={() => setPopover(null)}
            >
              <X size={14} />
            </Button>
            <h3>
              {popover === "notifications"
                ? "Notifications"
                : popover === "workspace"
                  ? org.name
                  : session.user.display_name}
            </h3>
            {popover === "workspace" ? (
              <div className="design-search-results">
                {session.organizations.map((item) => (
                  <Button
                    key={item.id}
                    variant="ghost"
                    onClick={() => {
                      select(item.id);
                      setPopover(null);
                    }}
                  >
                    {item.name}
                  </Button>
                ))}
              </div>
            ) : popover === "profile" ? (
              <>
                <p>{session.user.email}</p>
                <Button asChild variant="link">
                  <Link to="/team" onClick={() => setPopover(null)}>
                    Team &amp; organization
                  </Link>
                </Button>
                <Button
                  variant="outline"
                  onClick={() => void logout().catch(setError)}
                >
                  Sign out
                </Button>
              </>
            ) : (
              <p>
                Workspace notifications are not connected yet. Check each
                product for its verified status.
              </p>
            )}
          </div>
        )}
        <main className="page-content">
          <ErrorNotice error={error} />
          {children}
          <footer className="page-footer">
            <span>© 2026 Azums · Your funds. Your keys. Your control.</span>
            <span className="system-status">
              <i />
              {environment} workspace
            </span>
          </footer>
        </main>
      </div>
      <Dialog open={help} onOpenChange={setHelp}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Help &amp; support</DialogTitle>
            <DialogDescription>
              Get help with your Azums workspace.
            </DialogDescription>
          </DialogHeader>
          <div className="design-support-links">
            <a href="mailto:support@getazums.com">support@getazums.com</a>
            <a href="mailto:security@getazums.com">security@getazums.com</a>
            <p>
              Never share wallet credentials, passwords or recovery phrases.
            </p>
          </div>
        </DialogContent>
      </Dialog>
      <Dialog open={search} onOpenChange={setSearch}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Search workspace</DialogTitle>
            <DialogDescription>
              Find a page or connected wallet.
            </DialogDescription>
          </DialogHeader>
          <div className="search-field w-full">
            <Search />
            <input
              autoFocus
              aria-label="Search pages and wallets"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Search pages and wallets…"
            />
          </div>
          {pages
            .filter((page) =>
              page.name.toLowerCase().includes(query.toLowerCase()),
            )
            .map((page) => (
              <Button
                asChild
                variant="ghost"
                className="justify-between"
                key={page.name}
              >
                <Link to={page.path} onClick={() => setSearch(false)}>
                  {page.name}
                  <ChevronRight size={14} />
                </Link>
              </Button>
            ))}
          {wallets
            .filter(
              (wallet) =>
                query &&
                wallet.name.toLowerCase().includes(query.toLowerCase()),
            )
            .map((wallet) => (
              <Button
                asChild
                variant="ghost"
                className="justify-between"
                key={wallet.id}
              >
                <Link to="/wallets" onClick={() => setSearch(false)}>
                  <Wallet size={14} />
                  {wallet.name}
                  <ChevronRight size={14} />
                </Link>
              </Button>
            ))}
          {query &&
            !pages.some((page) =>
              page.name.toLowerCase().includes(query.toLowerCase()),
            ) &&
            !wallets.some((wallet) =>
              wallet.name.toLowerCase().includes(query.toLowerCase()),
            ) && <p className="detail-note">No matching pages or wallets.</p>}
        </DialogContent>
      </Dialog>
    </div>
  );
}
