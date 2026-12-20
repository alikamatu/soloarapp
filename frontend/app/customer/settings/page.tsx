import { PageHeader } from "@/components/layout/page-header";
import { AccountSettingsSections } from "@/components/settings/account-settings-sections";
import { ThemeToggle } from "@/components/theme/theme-toggle";
import { Badge } from "@/components/ui/badge";

export default function CustomerSettingsPage() {
  return (
    <div className="mx-auto max-w-5xl space-y-6">
      <PageHeader
        title="Account Settings"
        description="Manage appearance preferences, profile details, and password security."
        actions={<Badge variant="secondary">Customer</Badge>}
      />

      <section className="flex flex-col gap-4 bg-muted p-5 sm:flex-row sm:items-center sm:justify-between sm:p-6">
        <div className="space-y-1">
          <h2 className="text-base font-semibold tracking-[-0.015em]">
            Appearance
          </h2>
          <p className="text-sm text-muted-foreground">
            Choose Light, Dark, or follow your device System appearance by
            default.
          </p>
        </div>
        <ThemeToggle variant="segmented" />
      </section>

      <AccountSettingsSections />
    </div>
  );
}
