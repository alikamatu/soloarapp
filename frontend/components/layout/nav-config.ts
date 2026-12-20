export interface NavItem {
  label: string;
  href: string;
  icon:
    | "dashboard"
    | "auctions"
    | "imports"
    | "customers"
    | "bids"
    | "pricing"
    | "results"
    | "exports"
    | "reports"
    | "audit"
    | "settings"
    | "items"
    | "bulk"
    | "history"
    | "notifications";
}

export const ADMIN_NAV_ITEMS: NavItem[] = [
  { label: "Dashboard", href: "/admin/dashboard", icon: "dashboard" },
  { label: "Auctions", href: "/admin/auctions", icon: "auctions" },
  { label: "Imports", href: "/admin/imports", icon: "imports" },
  { label: "Customers", href: "/admin/customers", icon: "customers" },
  { label: "Bids", href: "/admin/bids", icon: "bids" },
  { label: "Pricing", href: "/admin/pricing", icon: "pricing" },
  { label: "Results", href: "/admin/results", icon: "results" },
  { label: "Exports", href: "/admin/exports", icon: "exports" },
  { label: "Reports", href: "/admin/reports", icon: "reports" },
  { label: "Audit Logs", href: "/admin/audit-logs", icon: "audit" },
  { label: "Settings", href: "/admin/settings", icon: "settings" },
];

export const CUSTOMER_NAV_ITEMS: NavItem[] = [
  { label: "Dashboard", href: "/customer/dashboard", icon: "dashboard" },
  { label: "Auctions", href: "/customer/auctions", icon: "auctions" },
  { label: "Items", href: "/customer/items", icon: "items" },
  { label: "Bulk Bidding", href: "/customer/bulk-bidding", icon: "bulk" },
  { label: "My Bids", href: "/customer/my-bids", icon: "bids" },
  { label: "History", href: "/customer/history", icon: "history" },
  {
    label: "Notifications",
    href: "/customer/notifications",
    icon: "notifications",
  },
  { label: "Settings", href: "/customer/settings", icon: "settings" },
];
