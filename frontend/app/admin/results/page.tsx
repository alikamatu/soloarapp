import { ModulePlaceholder } from "@/components/layout/module-placeholder";

export default function AdminResultsPage() {
  return (
    <ModulePlaceholder
      title="Auction Results"
      description="Import Verizon results workbooks, record winning outcomes, and log append-only result corrections."
      phase="Phase 6"
      endpoints={[
        "POST /api/v1/results/import",
        "POST /api/v1/results",
        "GET /api/v1/results",
      ]}
    />
  );
}
