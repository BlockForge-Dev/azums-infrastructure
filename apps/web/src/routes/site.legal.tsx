import { createFileRoute } from "@tanstack/react-router";
import { Link } from "@/components/site/router";
import { PageHero } from "@/components/site/ui";
import { meta } from "@/components/site/meta";

export const Route = createFileRoute("/site/legal")({
  head: () =>
    meta(
      "Website privacy & beta access",
      "How Azums handles website enquiries and beta requests.",
      "/site/legal",
    ),
  component: () => (
    <>
      <PageHero
        eyebrow="Legal"
        title="Website privacy & beta access"
        body="How we use the details you send when requesting access to Azums."
      />
      <section className="mx-auto max-w-3xl px-5 py-16 text-muted-foreground">
        <h2 className="mb-3 text-xl font-semibold text-foreground">
          Your website enquiry
        </h2>
        <p className="mb-5">
          We collect the business or project name, work email, optional company
          website, use case, expected volume and message you choose to submit.
          We use these details to review your request and contact you about beta
          access. This does not subscribe you to marketing emails or create an
          account.
        </p>
        <h2 className="mb-3 text-xl font-semibold text-foreground">
          Storage and email
        </h2>
        <p className="mb-5">
          Your request is stored with encrypted content in the Azums database
          and sent to our support inbox through Zoho Mail. We also email a
          receipt and thank-you confirmation to the work email you provide.
          Website submission content is removed from the database after 30 days
          by the mail worker. Email correspondence may remain in our mailbox
          while we handle your request. We retain technical request references
          and limited rate-limit records to prevent duplicate submissions and
          abuse.
        </p>
        <h2 className="mb-3 text-xl font-semibold text-foreground">
          Your choices
        </h2>
        <p className="mb-5">
          Please avoid sending passwords, private keys or sensitive financial
          documents. You can ask to correct or delete your enquiry, or withdraw
          permission for further contact, by emailing support@getazums.com. We
          may need to confirm that the request comes from you.
        </p>
        <h2 className="mb-3 text-xl font-semibold text-foreground">
          Beta access
        </h2>
        <p className="mb-5">
          Submitting a request does not guarantee access, activate a
          subscription or authorize payments. Any service agreement and
          applicable product terms will be provided before onboarding.
        </p>
        <p>
          Questions about privacy or data handling can go to{" "}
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
