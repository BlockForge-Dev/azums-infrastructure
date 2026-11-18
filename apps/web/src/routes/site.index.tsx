import { createFileRoute } from "@tanstack/react-router";
import { Home } from "@/components/site/home";
import { meta, SITE_URL } from "@/components/site/meta";
export const Route = createFileRoute("/site/")({
  head: () => {
    const m = meta(
      "Stablecoin infrastructure you can trust",
      "One unified platform for wallets, stablecoin payments, checkout, payouts, treasury and financial operations — with programmable controls and verifiable outcomes.",
      "/site",
    );
    return {
      ...m,
      scripts: [
        {
          type: "application/ld+json",
          children: JSON.stringify({
            "@context": "https://schema.org",
            "@type": "Organization",
            name: "AZUMS",
            url: SITE_URL + "/site",
            email: "support@getazums.com",
            description: "B2B non-custodial stablecoin infrastructure.",
          }),
        },
      ],
    };
  },
  component: Home,
});
