import { forwardRef, type ComponentProps, type ReactNode } from "react";
import { Link as RouterLink } from "@tanstack/react-router";
import { websiteOnly, sandboxHref } from "@/lib/public-site";
const publicPaths = [
  "/site",
  "/site/products",
  "/site/solutions",
  "/site/developers",
  "/site/pricing",
  "/site/security",
  "/site/faq",
  "/site/contact",
  "/site/legal",
  "/docs",
] as const;
function isPublic(path: string): path is (typeof publicPaths)[number] {
  return publicPaths.some((value) => value === path);
}
type Props = Pick<
  ComponentProps<typeof RouterLink>,
  "className" | "onClick" | "aria-current" | "aria-label" | "title"
> & {
  to: string;
  children?: ReactNode;
  params?: { slug: string };
  activeProps?: { className: string };
};
export const Link = forwardRef<HTMLAnchorElement, Props>(function Link(
  { to, params, ...props },
  ref,
) {
  const match = to.match(/^\/site\/(products|solutions)\/([^/]+)$/);
  if (match) {
    const slug = params?.slug ?? match[2]!;
    return match[1] === "products" ? (
      <RouterLink
        {...props}
        ref={ref}
        to="/site/products/$slug"
        params={{ slug }}
      />
    ) : (
      <RouterLink
        {...props}
        ref={ref}
        to="/site/solutions/$slug"
        params={{ slug }}
      />
    );
  }
  if (isPublic(to)) return <RouterLink {...props} ref={ref} to={to} />;
  const module = to === "/" ? "" : to.replace(/^\//, "");
  const known = [
    "",
    "wallets",
    "collections",
    "checkout",
    "payouts",
    "treasury",
    "gas",
    "cross-chain",
    "compliance",
    "outcomes",
    "recovery",
    "billing",
    "developers",
  ];
  if (!known.includes(module))
    throw Error("Unmapped public navigation destination");
  const base = websiteOnly
    ? sandboxHref || "https://app.getazums.com/app"
    : "/app";
  // Cross-deployment console links use navigation, never shared customer credentials.
  const { activeProps: _active, ...anchor } = props;
  return <a {...anchor} ref={ref} href={base + (module ? "/" + module : "")} />;
});
