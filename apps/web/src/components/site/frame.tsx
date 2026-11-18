import { useEffect, useState, type ReactNode } from "react";
import { SiteHeader, SiteFooter } from "./ui";
export function SiteFrame({ children }: { children: ReactNode }) {
  const [motion, setMotion] = useState(false);
  useEffect(() => setMotion(true), []);
  return (
    <div
      className={`site-root min-h-screen overflow-x-hidden bg-background text-foreground ${motion ? "lp-motion" : ""}`}
    >
      <a
        href="#main"
        className="sr-only focus:not-sr-only focus:fixed focus:left-3 focus:top-3 focus:z-50 focus:rounded-md focus:bg-primary focus:px-3 focus:py-2 focus:text-primary-foreground"
      >
        Skip to content
      </a>
      <SiteHeader />
      <main id="main">{children}</main>
      <SiteFooter />
    </div>
  );
}
