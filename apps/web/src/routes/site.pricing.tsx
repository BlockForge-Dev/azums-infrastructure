import { createFileRoute } from "@tanstack/react-router";
import { Pricing } from "@/components/site/pricing";
import { meta } from "@/components/site/meta";
export const Route = createFileRoute("/site/pricing")({
  head: () =>
    meta(
      "Pricing",
      "Proposed USD pricing from the Azums backend catalog. Production purchases remain closed.",
      "/site/pricing",
    ),
  component: Pricing,
});
