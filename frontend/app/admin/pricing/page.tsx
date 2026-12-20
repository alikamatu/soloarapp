import { ModulePlaceholder } from "@/components/layout/module-placeholder";

export default function AdminPricingPage() {
  return (
    <ModulePlaceholder
      title="Statistical Price Reference"
      description="Inspect historical submitted bids, winning prices, final prices, comparable item groups, and IQR warning thresholds."
      phase="Phase 5"
      endpoints={[
        "POST /api/v1/pricing/validate",
        "GET /api/v1/pricing/items/{id}",
      ]}
    />
  );
}
