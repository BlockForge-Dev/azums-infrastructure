import { useQuery } from "@tanstack/react-query";
import { loadServices } from "@/api/workflows";
import { ErrorNotice, useSession } from "./session";

export function ServiceGuide({ service }: { service: string }) {
  const { session, org } = useSession();
  const catalog = useQuery({
    queryKey: [
      session.user.id,
      org.environment,
      org.id,
      [...org.permissions].sort().join(","),
      "service-catalog",
    ],
    queryFn: ({ signal }) => loadServices(org, signal),
    retry: false,
  });
  const entry = catalog.data?.services.find((item) => item.id === service);
  return (
    <details className="panel product-secondary p-5">
      <summary className="cursor-pointer text-sm font-medium">
        How this service works
      </summary>
      <ErrorNotice error={catalog.error} />
      {catalog.isPending ? (
        <p role="status" className="mt-3 text-sm text-muted-foreground">
          Loading service details...
        </p>
      ) : !catalog.isError && entry ? (
        <div className="mt-4 space-y-3 text-sm text-muted-foreground">
          <p>{entry.purpose}</p>
          <p>
            <strong className="text-foreground">What we verify: </strong>
            {entry.reliability}
          </p>
          <p>
            <strong className="text-foreground">Your responsibility: </strong>
            {entry.customer_responsibility}
          </p>
          <p>{entry.detail}</p>
        </div>
      ) : null}
    </details>
  );
}
