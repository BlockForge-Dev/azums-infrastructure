import { createFileRoute, redirect } from "@tanstack/react-router";
export const Route = createFileRoute("/pay/$token")({
  beforeLoad: ({ params }) => {
    throw redirect({ to: "/checkout/$token", params: { token: params.token } });
  },
});
