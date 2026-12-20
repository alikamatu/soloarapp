import { ModulePlaceholder } from "@/components/layout/module-placeholder";

export default function CustomerMyBidsPage() {
  return (
    <ModulePlaceholder
      title="My Bids"
      description="Review your submitted bids and apply revisions where permitted by the confirmed auction policy."
      phase="Phase 4"
      endpoints={[
        "GET /api/v1/bids/my-bids",
        "GET /api/v1/bids/{id}",
        "PATCH /api/v1/bids/{id}",
      ]}
    />
  );
}
