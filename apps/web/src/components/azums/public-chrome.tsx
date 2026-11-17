import type { ReactNode } from "react";
import { Link } from "@tanstack/react-router";
import { BrandMark } from "../brand";
import { pilotHref, sandboxHref, websiteOnly } from "@/lib/public-site";

export function PublicHeader({ right }: { right?: ReactNode }) {
  return (
    <header className="sticky top-0 z-20 border-b border-border/70 bg-background/80 backdrop-blur">
      <div className="mx-auto flex max-w-6xl items-center justify-between gap-4 px-5 py-3">
        <Link
          to="/"
          className="flex items-center gap-2 font-semibold tracking-tight text-foreground"
        >
          <span className="text-primary">
            <BrandMark />
          </span>{" "}
          AZUMS
        </Link>
        <nav className="flex items-center gap-1 text-sm">
          <Link
            to="/pricing"
            className="rounded-md px-3 py-2 text-muted-foreground hover:text-foreground"
          >
            Pricing
          </Link>
          <Link
            to="/"
            className="hidden rounded-md px-3 py-2 text-muted-foreground hover:text-foreground sm:inline"
          >
            Product
          </Link>
          <Link
            to="/docs"
            className="rounded-md px-3 py-2 text-muted-foreground hover:text-foreground"
          >
            Docs
          </Link>
          {right ??
            (websiteOnly ? (
              <a
                href={sandboxHref || pilotHref}
                className="rounded-md bg-primary px-3 py-2 font-medium text-primary-foreground"
              >
                {sandboxHref ? "Sign in" : "Private pilot"}
              </a>
            ) : (
              <Link
                to="/app"
                className="rounded-md bg-primary px-3 py-2 font-medium text-primary-foreground hover:bg-primary/90"
              >
                Open console
              </Link>
            ))}
        </nav>
      </div>
    </header>
  );
}

export function PublicFooter() {
  return (
    <footer className="border-t border-border/70">
      <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-3 px-5 py-6 text-sm text-muted-foreground">
        <span>© 2026 AZUMS. Non-custodial stablecoin infrastructure.</span>
        <span className="flex gap-4">
          <Link to="/docs" className="hover:text-foreground">
            Developers
          </Link>
          {websiteOnly ? (
            <a
              href={sandboxHref || pilotHref}
              className="hover:text-foreground"
            >
              {sandboxHref ? "Sign in" : "Private pilot"}
            </a>
          ) : (
            <Link to="/app" className="hover:text-foreground">
              Console
            </Link>
          )}
        </span>
      </div>
    </footer>
  );
}
