import { createFileRoute } from "@tanstack/react-router";
import { LandingPage } from "@/components/marketing/landing-page";
export const Route = createFileRoute("/site")({
  head: () => ({
    meta: [
      { title: "Azums | Stablecoin infrastructure for fintech teams" },
      {
        name: "description",
        content:
          "Customer-controlled stablecoin infrastructure for collections, payment workflows and payouts. Explore the Azums platform, current service availability and developer API.",
      },
    ],
  }),
  component: LandingPage,
});
