import { z } from "zod";
import type { ProviderOperations } from "@/api/provider-generated";
export const VOLUME_OPTIONS = [
  "Under $100k",
  "$100k–$1M",
  "$1M–$10M",
  "$10M–$50M",
  "Over $50M",
  "Not sure yet",
] as const;
export const USE_CASES = [
  "Wallets",
  "Collections",
  "Checkout",
  "Payouts",
  "Treasury",
  "Cross-chain",
  "Gas sponsorship",
  "Other",
] as const;
const hasControls = (value: string, multiline = false) =>
  [...value].some((c) => {
    const code = c.charCodeAt(0);
    return (
      (code < 32 || (code >= 127 && code <= 159)) &&
      !(multiline && [9, 10, 13].includes(code))
    );
  });
export const contactSchema = z.object({
  businessName: z
    .string()
    .trim()
    .min(1, "Enter your business or project name")
    .max(120)
    .refine((v) => !hasControls(v), "Enter a single line of text"),
  workEmail: z.string().trim().email("Enter a valid work email").max(254),
  website: z
    .string()
    .trim()
    .max(255)
    .refine((v) => {
      if (!v) return true;
      try {
        const u = new URL(v);
        return (
          ["https:", "http:"].includes(u.protocol) &&
          u.hostname.includes(".") &&
          !u.username &&
          !u.password
        );
      } catch {
        return false;
      }
    }, "Enter a full URL, e.g. https://example.com"),
  useCase: z.enum(USE_CASES, { message: "Choose a use case" }),
  monthlyVolume: z.enum(VOLUME_OPTIONS, {
    message: "Choose an expected volume",
  }),
  message: z
    .string()
    .trim()
    .min(20, "Tell us a little more (20+ characters)")
    .max(2000)
    .refine((v) => !hasControls(v, true), "Enter a valid message"),
  consent: z
    .boolean()
    .refine((value) => value, {
      message: "Please read and accept the website privacy notice",
    })
    .transform(() => true as const),
  companyFax: z.string().max(0).default(""),
});
export type ContactInput = z.infer<typeof contactSchema>;
const receipt: z.ZodType<
  ProviderOperations["post_v1_public_beta-requests"]["response"]
> = z.object({ id: z.string().uuid(), status: z.literal("received") });
export class EnquiryError extends Error {
  constructor(public status?: number) {
    super(
      status === 429
        ? "Too many requests. Wait a minute, then retry this request."
        : status === 400
          ? "Check your form details and try again."
          : status === 503
            ? "Requests are temporarily unavailable. Retry or email support@getazums.com."
            : "We could not confirm your request. Retry the original request safely or email support@getazums.com.",
    );
  }
}
export async function submitEnquiry(input: ContactInput, id: string) {
  const body: ProviderOperations["post_v1_public_beta-requests"]["request"] =
    contactSchema.parse(input);
  z.string().uuid().parse(id);
  try {
    const response = await fetch("/v1/public/beta-requests", {
      method: "POST",
      credentials: "omit",
      cache: "no-store",
      redirect: "error",
      signal: AbortSignal.timeout(20000),
      headers: {
        "Content-Type": "application/json",
        "X-Azums-CSRF": "1",
        "Idempotency-Key": id,
      },
      body: JSON.stringify(body),
    });
    if (![200, 202].includes(response.status))
      throw new EnquiryError(response.status);
    return receipt.parse(await response.json());
  } catch (error) {
    if (error instanceof EnquiryError) throw error;
    throw new EnquiryError();
  }
}
