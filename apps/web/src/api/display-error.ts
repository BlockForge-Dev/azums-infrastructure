import { ApiError } from "./client";
import { StaffError } from "./staff";

// UI messages are selected here; exception text, response bodies and schema
// diagnostics must never become visible product copy.
export function displayError(
  error: unknown,
  context: "request" | "login" | "verification" = "request",
): string {
  if (error instanceof ApiError || error instanceof StaffError) {
    if (error instanceof ApiError && error.uncertain)
      return "We couldn't confirm the result. Check the original request before trying again.";
    if (error.status === 429)
      return "Too many attempts. Please wait a minute and try again.";
    if ([400, 401, 403].includes(error.status)) {
      if (context === "login") return "Incorrect email or password.";
      if (context === "verification") return "Incorrect verification code.";
    }
    if (error.status === 401) return "Please sign in again.";
    if (error.status === 402) return "Please review your billing to continue.";
    if (error.status === 403) return "You don't have access to this action.";
    if (error.status === 404) return "This item is unavailable.";
    if (error.status === 409)
      return "This item has changed. Please refresh and review it.";
  }
  return context === "login"
    ? "Unable to sign in. Please try again."
    : "Something went wrong. Please try again.";
}
