import { createFileRoute } from "@tanstack/react-router";
import { LockedCommandCenter } from "@/components/internal/locked";
export const Route = createFileRoute("/internal/$section")({
  head: () => ({
    meta: [
      { title: "Command Center · Azums" },
      { name: "robots", content: "noindex, nofollow" },
    ],
  }),
  component: LockedCommandCenter,
});
