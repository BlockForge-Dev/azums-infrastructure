import { createFileRoute } from "@tanstack/react-router";
import { PublicCheckout } from "@/components/connected/checkout";
export const Route = createFileRoute("/checkout/$token")({ component: Screen });
function Screen() {
  const { token } = Route.useParams();
  return <PublicCheckout token={token} />;
}
