import { createFileRoute } from "@tanstack/react-router";
import { useState, type FormEvent } from "react";
import { Mail } from "lucide-react";
import { PageHero } from "@/components/site/ui";
import { meta } from "@/components/site/meta";
import {
  VOLUME_OPTIONS,
  contactSchema,
  contactDraft,
  type ContactInput,
} from "@/components/site/contact";
export const Route = createFileRoute("/site/contact")({
  head: () =>
    meta(
      "Contact sales",
      "Tell us what you are building and prepare an email enquiry.",
      "/site/contact",
    ),
  component: Contact,
});
const uses = [
  "Wallets",
  "Collections",
  "Checkout",
  "Payouts",
  "Treasury",
  "Cross-chain",
  "Gas sponsorship",
  "Other",
];
const control =
  "rounded-lg border border-border bg-background px-3 py-2.5 outline-hidden focus:border-primary aria-[invalid=true]:border-destructive";
function Contact() {
  const [value, setValue] = useState({
    businessName: "",
    workEmail: "",
    website: "",
    useCase: "",
    monthlyVolume: "",
    message: "",
  });
  const [errors, setErrors] = useState<
    Partial<Record<keyof ContactInput, string>>
  >({});
  const [draft, setDraft] = useState<string>();
  function submit(event: FormEvent) {
    event.preventDefault();
    setDraft(undefined);
    const parsed = contactSchema.safeParse(value);
    if (!parsed.success) {
      const next: Partial<Record<keyof ContactInput, string>> = {};
      for (const issue of parsed.error.issues)
        next[issue.path[0] as keyof ContactInput] ??= issue.message;
      setErrors(next);
      return;
    }
    setErrors({});
    setDraft(contactDraft(parsed.data));
  }
  function field(key: keyof ContactInput, text: string, type = "text") {
    return (
      <label className="grid gap-1.5 text-sm">
        <span className="font-medium">{text}</span>
        <input
          type={type}
          aria-label={text}
          className={control}
          value={value[key]}
          onChange={(e) => {
            setDraft(undefined);
            setValue({ ...value, [key]: e.target.value });
          }}
          aria-invalid={!!errors[key]}
          aria-describedby={errors[key] ? `${key}-error` : undefined}
        />
        {errors[key] && (
          <span
            id={`${key}-error`}
            role="alert"
            className="text-xs text-destructive"
          >
            {errors[key]}
          </span>
        )}
      </label>
    );
  }
  return (
    <>
      <PageHero
        eyebrow="Contact sales"
        title={
          <>
            Bring us your <em>payment workflow.</em>
          </>
        }
        body="Tell us what you are building. Prepare an enquiry for support@getazums.com."
      />
      <section className="mx-auto grid max-w-7xl gap-10 px-5 py-16 lg:grid-cols-[1.4fr_1fr]">
        <form
          onSubmit={submit}
          noValidate
          className="grid gap-4 rounded-2xl border border-border bg-card p-6 sm:grid-cols-2"
        >
          {field("businessName", "Business name *")}
          {field("workEmail", "Work email *", "email")}
          {field("website", "Company website", "url")}
          <label className="grid gap-1.5 text-sm">
            <span className="font-medium">Use case *</span>
            <select
              className={control}
              aria-label="Use case *"
              value={value.useCase}
              onChange={(e) => {
                setDraft(undefined);
                setValue({ ...value, useCase: e.target.value });
              }}
              aria-invalid={!!errors.useCase}
            >
              <option value="">Choose…</option>
              {uses.map((v) => (
                <option key={v}>{v}</option>
              ))}
            </select>
            {errors.useCase && (
              <span role="alert" className="text-xs text-destructive">
                {errors.useCase}
              </span>
            )}
          </label>
          <label className="grid gap-1.5 text-sm">
            <span className="font-medium">Expected monthly volume *</span>
            <select
              className={control}
              aria-label="Expected monthly volume *"
              value={value.monthlyVolume}
              onChange={(e) => {
                setDraft(undefined);
                setValue({ ...value, monthlyVolume: e.target.value });
              }}
              aria-invalid={!!errors.monthlyVolume}
            >
              <option value="">Choose…</option>
              {VOLUME_OPTIONS.map((v) => (
                <option key={v}>{v}</option>
              ))}
            </select>
            {errors.monthlyVolume && (
              <span role="alert" className="text-xs text-destructive">
                {errors.monthlyVolume}
              </span>
            )}
          </label>
          <label className="grid gap-1.5 text-sm sm:col-span-2">
            <span className="font-medium">Message *</span>
            <textarea
              aria-label="Message *"
              rows={5}
              className={control}
              value={value.message}
              onChange={(e) => {
                setDraft(undefined);
                setValue({ ...value, message: e.target.value });
              }}
              aria-invalid={!!errors.message}
            />
            {errors.message && (
              <span role="alert" className="text-xs text-destructive">
                {errors.message}
              </span>
            )}
          </label>
          <div className="space-y-3 sm:col-span-2">
            <p className="text-sm text-muted-foreground">
              This form prepares an email draft. Nothing is submitted or sent by
              this page.
            </p>
            <button
              type="submit"
              className="inline-flex items-center gap-2 rounded-lg bg-primary px-5 py-3 font-medium text-primary-foreground"
            >
              <Mail className="h-4 w-4" />
              Prepare email enquiry
            </button>
            {draft && (
              <div
                role="status"
                className="rounded-xl border border-border bg-background p-4"
              >
                <p>
                  Email draft ready. Open it in your email app, review the
                  details and send it yourself.
                </p>
                <a
                  href={draft}
                  className="mt-3 inline-flex rounded-lg border border-border px-4 py-2 text-sm font-medium"
                >
                  Open email draft
                </a>
              </div>
            )}
          </div>
        </form>
        <aside className="space-y-4 text-sm text-muted-foreground">
          <div className="rounded-2xl border border-border bg-card p-6">
            <h2 className="font-semibold text-foreground">Email</h2>
            <a
              href="mailto:support@getazums.com"
              className="mt-1 block text-primary"
            >
              support@getazums.com
            </a>
          </div>
          <div className="rounded-2xl border border-border bg-card p-6">
            <h2 className="font-semibold text-foreground">What happens next</h2>
            <p className="mt-1">
              Once you send the email, we can review your workflow and follow up
              about access and pilot terms.
            </p>
          </div>
        </aside>
      </section>
    </>
  );
}
