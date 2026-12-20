import { ModulePlaceholder } from "@/components/layout/module-placeholder";

export default function AdminExportsPage() {
  return (
    <ModulePlaceholder
      title="Consolidated Exports"
      description="Generate, review, download, and regenerate consolidated Verizon bid workbooks with full export history."
      phase="Phase 6"
      endpoints={[
        "POST /api/v1/exports",
        "GET /api/v1/exports/{id}",
        "GET /api/v1/exports/{id}/download",
      ]}
    />
  );
}
