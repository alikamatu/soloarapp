import { PageHeader } from "@/components/layout/page-header";
import { Badge } from "@/components/ui/badge";

export interface ModulePlaceholderProps {
  title: string;
  description: string;
  phase: string;
  endpoints?: string[];
}

export function ModulePlaceholder({
  title,
  description,
  phase,
  endpoints = [],
}: ModulePlaceholderProps) {
  return (
    <div className="mx-auto max-w-5xl space-y-8">
      <PageHeader
        title={title}
        description={description}
        actions={<Badge variant="secondary">{phase}</Badge>}
      />

      <section className="space-y-3">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
          Module Foundation Ready
        </h2>
        <p className="max-w-2xl text-sm leading-relaxed text-muted-foreground">
          This route shell is connected to the borderless mobile-first shell,
          default skeleton loader, smooth route transitions, and typed API
          client. Workflows will be wired once backend endpoints and client
          rules are finalized.
        </p>
      </section>

      {endpoints.length > 0 ? (
        <section className="space-y-3">
          <h3 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
            Planned API Endpoints
          </h3>
          <ul className="space-y-1 font-mono text-xs text-foreground">
            {endpoints.map((endpoint) => (
              <li
                key={endpoint}
                className="flex items-center justify-between bg-muted px-4 py-3 transition-colors hover:bg-secondary"
              >
                <span>{endpoint}</span>
                <span className="text-[11px] text-muted-foreground">REST</span>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
    </div>
  );
}
