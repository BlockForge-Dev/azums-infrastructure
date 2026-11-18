import { createFileRoute } from "@tanstack/react-router";
import { Home } from "@/components/site/home";
import { SiteFrame } from "@/components/site/frame";
import { meta } from "@/components/site/meta";
export const Route = createFileRoute("/")({
  head: () =>
    meta(
      "Stablecoin infrastructure",
      "Customer-controlled stablecoin infrastructure for financial builders. Production payments remain closed.",
      "/",
    ),
  component: () => (
    <SiteFrame>
      <Home />
    </SiteFrame>
  ),
});
