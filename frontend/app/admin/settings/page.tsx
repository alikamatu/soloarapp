import { PriceGuardSettingsSection } from "@/components/admin/settings/price-guard-settings";
import { PageHeader } from "@/components/layout/page-header";
import { AccountSettingsSections } from "@/components/settings/account-settings-sections";
import { ThemeToggle } from "@/components/theme/theme-toggle";
import { Badge } from "@/components/ui/badge";

export default function AdminSettingsPage() {
  return (
    <div className="space-y-6">
      <PageHeader
        title="Administrator Settings"
        description="Manage appearance, administrator profile details, and account password security."
        actions={<Badge variant="secondary">Administrator</Badge>}
      />

      <section className="flex flex-col gap-4 bg-muted p-5 sm:flex-row sm:items-center sm:justify-between sm:p-6">
        <div className="space-y-1">
          <h2 className="text-base font-semibold tracking-[-0.015em]">
            Appearance
          </h2>
          <p className="text-sm text-muted-foreground">
            Choose Light, Dark, or match your device System setting by default.
          </p>
        </div>
        <ThemeToggle variant="segmented" />
      </section>

      <PriceGuardSettingsSection />

      <AccountSettingsSections />
    </div>
  );
}
