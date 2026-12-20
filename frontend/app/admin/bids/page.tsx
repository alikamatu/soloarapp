import { ModulePlaceholder } from "@/components/layout/module-placeholder";

export default function AdminBidsPage() {
  return (
    <ModulePlaceholder
      title="Bids"
      description="Search and review all customer individual and bulk bid submissions filtered by auction, item, or customer."
      phase="Phase 4"
      endpoints={["GET /api/v1/bids/{id}", "GET /api/v1/reports/bid-summary"]}
    />
  );
}
