import { createFileRoute } from "@tanstack/react-router";
import { Link } from "@/components/site/router";
import { PageHero } from "@/components/site/ui";
import { meta } from "@/components/site/meta";

export const Route = createFileRoute("/site/legal")({
  head: () =>
    meta(
      "Terms & Privacy",
      "Azums terms of service and privacy policy.",
      "/site/legal",
    ),
  component: () => (
    <>
      <PageHero
        eyebrow="Legal"
        title="Terms & Privacy"
        body="Our terms of service and privacy policy will be published here before the private beta."
      />
      <section className="mx-auto max-w-3xl px-5 py-16 text-muted-foreground">
        <p>
          Until then, questions about terms, privacy or data handling can go to{" "}
          <a className="text-primary" href="mailto:support@getazums.com">
            support@getazums.com
          </a>
          .
        </p>
        <Link to="/site/contact" className="mt-6 inline-block text-primary">
          Contact us →
        </Link>
      </section>
    </>
  ),
});
