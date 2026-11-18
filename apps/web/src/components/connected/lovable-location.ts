import { useLocation as useRouterLocation } from "@tanstack/react-router";
export function useLocation(options: {
  select: (location: { pathname: string }) => string;
}) {
  const pathname = useRouterLocation({ select: (l) => l.pathname });
  return options.select({
    pathname: pathname.replace(/^\/app(?=\/|$)/, "") || "/",
  });
}
