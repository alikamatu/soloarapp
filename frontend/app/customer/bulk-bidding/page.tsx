import { ModulePlaceholder } from "@/components/layout/module-placeholder";

export default function CustomerBulkBiddingPage() {
  return (
    <ModulePlaceholder
      title="Bulk Bidding"
      description="Select multiple published items, review row-level validation and statistical price warnings, and submit bids together."
      phase="Phase 4–5"
      endpoints={[
        "POST /api/v1/pricing/validate",
        "POST /api/v1/bids/bulk",
      ]}
    />
  );
}
