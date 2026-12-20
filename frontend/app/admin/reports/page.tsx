import { ModulePlaceholder } from "@/components/layout/module-placeholder";

export default function AdminReportsPage() {
  return (
    <ModulePlaceholder
      title="Reports"
      description="Auction summaries, bid summaries, and operational reporting."
      phase="Phase 6"
      endpoints={[
        "GET /api/v1/reports/auction-summary",
        "GET /api/v1/reports/bid-summary",
      ]}
    />
  );
}
