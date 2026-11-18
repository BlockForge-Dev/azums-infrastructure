import { z } from "zod";
export const VOLUME_OPTIONS = [
  "Under $100k",
  "$100k–$1M",
  "$1M–$10M",
  "$10M–$50M",
  "Over $50M",
] as const;
export const contactSchema = z.object({
  businessName: z.string().trim().min(1, "Enter your business name").max(120),
  workEmail: z.string().trim().email("Enter a valid work email").max(255),
  website: z
    .string()
    .trim()
    .max(255)
    .refine(
      (v) => v === "" || /^https?:\/\/[^\s.]+\.[^\s]+$/i.test(v),
      "Enter a full URL, e.g. https://example.com",
    ),
  useCase: z.string().trim().min(1, "Choose a use case").max(80),
  monthlyVolume: z.enum(VOLUME_OPTIONS, {
    message: "Choose an expected volume",
  }),
  message: z
    .string()
    .trim()
    .min(20, "Tell us a little more (20+ characters)")
    .max(2000),
});
export type ContactInput = z.infer<typeof contactSchema>;

export function contactDraft(value: ContactInput): string {
  const input = contactSchema.parse(value);
  return `mailto:support@getazums.com?subject=${encodeURIComponent(`Azums enquiry — ${input.businessName.replace(/[\r\n]+/g, " ")}`)}&body=${encodeURIComponent(
    Object.entries(input)
      .map(([key, value]) => `${key}: ${value}`)
      .join("\n"),
  )}`;
}
