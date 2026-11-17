import { createFileRoute } from "@tanstack/react-router";
import { PricingPage } from "@/components/marketing/pricing-page";
export const Route = createFileRoute("/pricing")({
  head: () => ({
    meta: [
      { title: "Azums pricing | Proposed subscription plans" },
      {
        name: "description",
        content:
          "Explore the proposed Azums USD pricing catalog, included usage and explicit renewal terms. Production purchases are not enabled.",
      },
    ],
  }),
  component: PricingPage,
});
