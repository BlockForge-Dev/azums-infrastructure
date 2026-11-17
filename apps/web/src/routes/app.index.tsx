import { createFileRoute } from "@tanstack/react-router";
import { ModuleScreen } from "@/components/connected/module-screen";
export const Route = createFileRoute("/app/")({
  component: () => <ModuleScreen name="overview" />,
});
