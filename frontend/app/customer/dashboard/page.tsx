import { ModulePlaceholder } from "@/components/layout/module-placeholder";

export default function CustomerDashboardPage() {
  return (
    <ModulePlaceholder
      title="Customer Dashboard"
      description="Overview of published auctions available to your account and your recent bidding summary."
      phase="Phase 2–3"
      endpoints={["GET /api/v1/auctions", "GET /api/v1/bids/my-bids"]}
    />
  );
}
