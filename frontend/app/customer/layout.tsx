import * as React from "react";

import { RoleGuard } from "@/components/auth/role-guard";
import { AppShell } from "@/components/layout/app-shell";
import { CUSTOMER_NAV_ITEMS } from "@/components/layout/nav-config";

export default function CustomerLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <RoleGuard allowedRole="customer">
      <AppShell role="customer" items={CUSTOMER_NAV_ITEMS}>
        {children}
      </AppShell>
    </RoleGuard>
  );
}
