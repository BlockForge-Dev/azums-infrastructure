// Only these deliberately public build settings belong in the browser bundle.
export const websiteOnly =
  import.meta.env["VITE_AZUMS_WEBSITE_ONLY"] === "true";
const candidate = (
  import.meta.env["VITE_AZUMS_PILOT_EMAIL"] ?? "support@getazums.com"
).trim();
export const pilotEmail =
  /^[A-Za-z0-9.!#$%&'*+/=?^_`{|}~-]+@[A-Za-z0-9](?:[A-Za-z0-9.-]*[A-Za-z0-9])?\.[A-Za-z]{2,}$/.test(
    candidate,
  ) && candidate.length <= 254
    ? candidate
    : "";
export const pilotMailto = pilotEmail
  ? `mailto:${pilotEmail.split("@").map(encodeURIComponent).join("@")}`
  : "";
export const pilotHref = pilotEmail
  ? `${pilotMailto}?subject=${encodeURIComponent("Azums private pilot enquiry")}`
  : "#contact";
