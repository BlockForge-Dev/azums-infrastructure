import { forwardRef, type ComponentProps, type ReactNode } from "react";
import { Link as RouterLink } from "@tanstack/react-router";
export const Link = forwardRef<
  HTMLAnchorElement,
  Pick<
    ComponentProps<typeof RouterLink>,
    "className" | "onClick" | "aria-current" | "aria-label" | "title"
  > & { to: string; children?: ReactNode }
>(function Link({ to, ...props }, ref) {
  if (to === "/internal")
    return <RouterLink {...props} to="/internal" ref={ref} />;
  if (to === "/docs") return <a {...props} href="/docs" ref={ref} />;
  if (to === "/site") return <RouterLink {...props} to="/site" ref={ref} />;
  if (to === "/")
    return (
      <RouterLink
        {...props}
        to="/app"
        activeOptions={{ exact: true }}
        ref={ref}
      />
    );
  return (
    <RouterLink
      {...props}
      to="/app/$module"
      params={{ module: to.slice(1) }}
      ref={ref}
    />
  );
});
