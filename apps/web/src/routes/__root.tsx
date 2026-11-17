import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
  Outlet,
  createRootRouteWithContext,
  HeadContent,
  Scripts,
} from "@tanstack/react-router";
import type { ReactNode } from "react";
import css from "../styles.css?url";
export const Route = createRootRouteWithContext<{ queryClient: QueryClient }>()(
  {
    head: () => ({
      meta: [
        { charSet: "utf-8" },
        { name: "viewport", content: "width=device-width, initial-scale=1" },
        { name: "referrer", content: "no-referrer" },
        { title: "Azums · Stablecoin infrastructure" },
      ],
      links: [
        { rel: "stylesheet", href: css },
        { rel: "icon", type: "image/svg+xml", href: "/azums-mark.svg" },
      ],
    }),
    shellComponent: ({ children }: { children: ReactNode }) => (
      <html lang="en">
        <head>
          <HeadContent />
        </head>
        <body>
          {children}
          <Scripts />
        </body>
      </html>
    ),
    component: Root,
    errorComponent: () => (
      <main className="auth-frame">
        <h1>This page is unavailable</h1>
        <a href="/app">Open your workspace</a>
      </main>
    ),
    notFoundComponent: () => (
      <main className="auth-frame">
        <h1>Page not found</h1>
        <a href="/site">Visit Azums</a>
      </main>
    ),
  },
);
function Root() {
  const { queryClient } = Route.useRouteContext();
  return (
    <QueryClientProvider client={queryClient}>
      <Outlet />
    </QueryClientProvider>
  );
}
