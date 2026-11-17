import { createFileRoute, notFound } from "@tanstack/react-router";
import { ModuleScreen } from "@/components/connected/module-screen";
import { modules, type ModuleName } from "@/components/connected/modules";
export const Route = createFileRoute("/app/$module")({
  beforeLoad: ({ params }) => {
    if (!Object.hasOwn(modules, params.module)) throw notFound();
  },
  component: Screen,
});
function Screen() {
  const { module } = Route.useParams();
  return <ModuleScreen key={module} name={module as ModuleName} />;
}
