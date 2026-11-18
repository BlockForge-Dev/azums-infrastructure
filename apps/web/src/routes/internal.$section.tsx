import { createFileRoute } from "@tanstack/react-router";
import { StaffConsole } from "@/components/internal/console";
export const Route = createFileRoute("/internal/$section")({
  head: () => ({
    meta: [
      { title: "Command Center · Azums" },
      { name: "robots", content: "noindex, nofollow" },
    ],
  }),
  component: StaffConsole,
});
