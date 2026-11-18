import { createFileRoute } from "@tanstack/react-router";
import { useRef, useState, type FormEvent } from "react";
import { Check, Mail } from "lucide-react";
import { PageHero } from "@/components/site/ui";
import { meta } from "@/components/site/meta";
import {
  VOLUME_OPTIONS,
  contactSchema,
  submitEnquiry,
  EnquiryError,
  type ContactInput,
} from "@/components/site/contact";
import {
  Dialog,
  DialogContent,
  DialogTitle,
  DialogDescription,
  DialogClose,
} from "@/components/ui/dialog";
const emptyForm = {
  businessName: "",
  workEmail: "",
  website: "",
  useCase: "",
  monthlyVolume: "",
  message: "",
  consent: false,
  companyFax: "",
};
export const Route = createFileRoute("/site/contact")({
  head: () =>
    meta(
      "Request beta access",
      "Tell us what you are building and request beta access to Azums.",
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
  const [value, setValue] = useState(emptyForm);
  const [errors, setErrors] = useState<
    Partial<Record<keyof ContactInput, string>>
  >({});
  const [submitted, setSubmitted] = useState(false);
  const submitButton = useRef<HTMLButtonElement>(null);
  const [busy, setBusy] = useState(false),
    [uncertain, setUncertain] = useState(false),
    [failure, setFailure] = useState("");
  const attempt = useRef<{ id: string; input: ContactInput } | null>(null),
    inFlight = useRef(false);
  function change<K extends keyof typeof value>(
    key: K,
    next: (typeof value)[K],
  ) {
    setValue((previous) => ({ ...previous, [key]: next }));
    setErrors((previous) => {
      const next = { ...previous };
      delete next[key];
      return next;
    });
  }
  async function submit(event: FormEvent) {
    event.preventDefault();
    if (inFlight.current || submitted) return;
    let request = attempt.current;
    if (!uncertain || !request) {
      const parsed = contactSchema.safeParse(value);
      if (!parsed.success) {
        const next: Partial<Record<keyof ContactInput, string>> = {};
        for (const issue of parsed.error.issues)
          next[issue.path[0] as keyof ContactInput] ??= issue.message;
        setErrors(next);
        return;
      }
      request = { id: crypto.randomUUID(), input: parsed.data };
      attempt.current = request;
    }
    setErrors({});
    setFailure("");
    setBusy(true);
    inFlight.current = true;
    try {
      await submitEnquiry(request.input, request.id);
      setValue(emptyForm);
      attempt.current = null;
      setSubmitted(true);
      setUncertain(false);
    } catch (e) {
      setFailure(
        e instanceof Error
          ? e.message
          : "Your request could not be confirmed. Please retry.",
      );
      setUncertain(!(e instanceof EnquiryError && e.status === 400));
    } finally {
      setBusy(false);
      inFlight.current = false;
    }
  }
  function field(
    key: "businessName" | "workEmail" | "website",
    text: string,
    type = "text",
  ) {
    return (
      <label className="grid gap-1.5 text-sm">
        <span className="font-medium">{text}</span>
        <input
          disabled={busy || uncertain}
          required={key !== "website"}
          maxLength={key === "businessName" ? 120 : 254}
          name={key}
          autoComplete={
            key === "workEmail"
              ? "email"
              : key === "businessName"
                ? "organization"
                : "url"
          }
          type={type}
          aria-label={text}
          className={control}
          value={value[key]}
          onChange={(e) => {
            change(key, e.target.value);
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
      <Dialog open={submitted} onOpenChange={setSubmitted}>
        <DialogContent
          className="max-w-[calc(100%-2.5rem)] rounded-2xl border-border bg-card p-8 text-center sm:max-w-md"
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            submitButton.current?.focus();
          }}
        >
          <div
            className="mx-auto flex size-14 items-center justify-center rounded-full bg-primary/10 text-primary"
            aria-hidden="true"
          >
            <Check className="size-7" />
          </div>
          <DialogTitle className="text-2xl">Submitted. Thank you!</DialogTitle>
          <DialogDescription className="text-base leading-relaxed">
            Your beta request has been received. We will email your confirmation
            and follow up with next steps.
          </DialogDescription>
          <DialogClose className="mt-2 min-h-12 rounded-lg bg-primary px-5 py-3 font-medium text-primary-foreground">
            Done
          </DialogClose>
        </DialogContent>
      </Dialog>
      <PageHero
        eyebrow="Private beta"
        title={
          <>
            Build with <em>Azums.</em>
          </>
        }
        body="Tell us about your business and the payment workflow you want to build. Request beta access and we will follow up by email."
      />
      <section className="mx-auto grid max-w-7xl gap-10 px-5 py-16 lg:grid-cols-[1.4fr_1fr]">
        <form
          onSubmit={(event) => void submit(event)}
          noValidate
          className="grid gap-4 rounded-2xl border border-border bg-card p-6 sm:grid-cols-2"
        >
          {field("businessName", "Business or project name *")}
          {field("workEmail", "Work email *", "email")}
          {field("website", "Company website", "url")}
          <label className="grid gap-1.5 text-sm">
            <span className="font-medium">Use case *</span>
            <select
              disabled={busy || uncertain}
              className={control}
              aria-label="Use case *"
              value={value.useCase}
              onChange={(e) => {
                change("useCase", e.target.value);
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
              disabled={busy || uncertain}
              className={control}
              aria-label="Expected monthly volume *"
              value={value.monthlyVolume}
              onChange={(e) => {
                change("monthlyVolume", e.target.value);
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
              maxLength={2000}
              minLength={20}
              disabled={busy || uncertain}
              className={control}
              value={value.message}
              onChange={(e) => {
                change("message", e.target.value);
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
            <label className="absolute -left-[10000px]" aria-hidden="true">
              Company fax
              <input
                name="companyFax"
                autoComplete="off"
                tabIndex={-1}
                value={value.companyFax}
                onChange={(e) => change("companyFax", e.target.value)}
              />
            </label>
            <label className="flex items-start gap-3 text-sm leading-relaxed">
              <input
                disabled={busy || uncertain}
                type="checkbox"
                className="mt-1 accent-primary"
                checked={value.consent}
                onChange={(e) => change("consent", e.target.checked)}
                aria-invalid={!!errors.consent}
              />
              <span>
                I have read the{" "}
                <a
                  href="/site/legal"
                  className="text-primary underline underline-offset-4"
                >
                  website privacy notice
                </a>{" "}
                and agree to be contacted about this request.
              </span>
            </label>
            {errors.consent && (
              <p role="alert" className="text-xs text-destructive">
                {errors.consent}
              </p>
            )}
            <p className="text-xs text-muted-foreground">
              We use these details to review your application and reply. Please
              leave out passwords and private keys.
            </p>
            {failure && (
              <p
                role="alert"
                className="rounded-lg border border-destructive/30 p-3 text-sm text-destructive"
              >
                {failure}
              </p>
            )}
            {
              <button
                ref={submitButton}
                type="submit"
                disabled={busy}
                className="inline-flex min-h-12 w-full items-center justify-center gap-2 rounded-lg bg-primary px-5 py-3 font-medium text-primary-foreground disabled:opacity-60 sm:w-auto"
              >
                <Mail className="h-4 w-4" />
                {busy
                  ? "Submitting your request..."
                  : uncertain
                    ? "Retry original request"
                    : "Request beta access"}
              </button>
            }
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
              We review your business and workflow, then reply to your work
              email about beta access and next steps. A request does not create
              an account or guarantee access.
            </p>
          </div>
        </aside>
      </section>
    </>
  );
}
