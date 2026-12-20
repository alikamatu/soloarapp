import * as React from "react";

import { RoleGuard } from "@/components/auth/role-guard";
import { AppShell } from "@/components/layout/app-shell";
import { ADMIN_NAV_ITEMS } from "@/components/layout/nav-config";

export default function AdminLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <RoleGuard allowedRole="admin">
      <AppShell role="admin" items={ADMIN_NAV_ITEMS}>
        {children}
      </AppShell>
    </RoleGuard>
  );
}
