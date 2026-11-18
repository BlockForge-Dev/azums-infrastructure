import { createFileRoute } from "@tanstack/react-router";
import { Pricing } from "@/components/site/pricing";
import { SiteFrame } from "@/components/site/frame";
import { meta } from "@/components/site/meta";
export const Route = createFileRoute("/pricing")({
  head: () =>
    meta(
      "Pricing",
      "Proposed USD subscription pricing from the Azums backend catalog. Production purchases remain closed.",
      "/pricing",
    ),
  component: () => (
    <SiteFrame>
      <Pricing />
    </SiteFrame>
  ),
});
