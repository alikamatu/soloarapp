import { ModulePlaceholder } from "@/components/layout/module-placeholder";

export default function CustomerHistoryPage() {
  return (
    <ModulePlaceholder
      title="Auction History & Outcomes"
      description="View previous auction participation, submitted bid records, and relevant winning or unsuccessful outcomes."
      phase="Phase 6"
      endpoints={["GET /api/v1/bids/my-bids", "GET /api/v1/results"]}
    />
  );
}
