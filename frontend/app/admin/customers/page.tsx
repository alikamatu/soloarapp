"use client";

import * as React from "react";
import {
  CheckCircle2,
  KeyRound,
  LogOut,
  MailCheck,
  MoreHorizontal,
  RefreshCw,
  Search,
  Send,
  ShieldBan,
  SlidersHorizontal,
  UserPlus,
  X,
} from "lucide-react";

import { BiddersPanel } from "@/components/admin/bidders/bidders-panel";
import { CustomerCreateDialog } from "@/components/admin/customers/customer-create-dialog";
import { CustomerDetailSheet } from "@/components/admin/customers/customer-detail-sheet";
import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { PageHeader } from "@/components/layout/page-header";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { DataTableShell } from "@/components/tables/data-table-shell";
import { Avatar } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog } from "@/components/ui/dialog";
import { DropdownMenu } from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { useToast } from "@/components/ui/toast";
import { useSession } from "@/hooks/use-session";
import { getErrorMessage } from "@/lib/api";
import { usersApi, type ListUsersQuery } from "@/lib/users";
import type { PaginationMeta } from "@/types/api";
import type {
  UserRecord,
  UserRole,
  UserStats,
  UserStatus,
} from "@/types/domain";

const ROLE_FILTER_OPTIONS = [
  { value: "", label: "All roles" },
  { value: "customer", label: "Customers" },
  { value: "admin", label: "Administrators" },
];

type SortKey =
  | "created_at:desc"
  | "last_login_at:desc"
  | "full_name:asc"
  | "email:asc";

const SORT_OPTIONS: { value: SortKey; label: string }[] = [
  { value: "created_at:desc", label: "Newest accounts" },
  { value: "last_login_at:desc", label: "Recent sign-in" },
  { value: "full_name:asc", label: "Name (A–Z)" },
  { value: "email:asc", label: "Email (A–Z)" },
];

function parseSortKey(key: SortKey): Pick<ListUsersQuery, "sort_by" | "sort_dir"> {
  const [sort_by, sort_dir] = key.split(":") as [
    ListUsersQuery["sort_by"],
    ListUsersQuery["sort_dir"],
  ];
  return { sort_by, sort_dir };
}

function statusBadgeVariant(status: UserStatus) {
  if (status === "active") return "success" as const;
  if (status === "suspended") return "destructive" as const;
  return "warning" as const;
}

function formatDateShort(iso: string | null): string {
  if (!iso) return "Never";
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "—";
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
  }).format(parsed);
}

interface StatusModalState {
  mode: "single" | "bulk";
  records: UserRecord[];
  targetStatus: UserStatus;
}

export default function AdminCustomersPage() {
  const { toast } = useToast();
  const { user: currentAdmin } = useSession();

  const [users, setUsers] = React.useState<UserRecord[]>([]);
  const [pagination, setPagination] = React.useState<
    PaginationMeta | undefined
  >(undefined);
  const [stats, setStats] = React.useState<UserStats | null>(null);

  const [page, setPage] = React.useState(1);
  const [searchInput, setSearchInput] = React.useState("");
  const [debouncedSearch, setDebouncedSearch] = React.useState("");
  const [roleFilter, setRoleFilter] = React.useState<UserRole | "">("");
  const [statusFilter, setStatusFilter] = React.useState<UserStatus | "">("");
  const [sortKey, setSortKey] = React.useState<SortKey>("created_at:desc");
  const [reloadTick, setReloadTick] = React.useState(0);

  const [isLoadingList, setIsLoadingList] = React.useState(true);
  const [isLoadingStats, setIsLoadingStats] = React.useState(true);
  const [listError, setListError] = React.useState<unknown>(null);

  const [selectedIds, setSelectedIds] = React.useState<Set<string>>(new Set());

  const [view, setView] = React.useState<"accounts" | "bidders">("accounts");
  const [createOpen, setCreateOpen] = React.useState(false);
  const [inspectUserId, setInspectUserId] = React.useState<string | null>(null);
  const [statusModal, setStatusModal] = React.useState<StatusModalState | null>(
    null,
  );
  const [modalReason, setModalReason] = React.useState("");
  const [modalNotify, setModalNotify] = React.useState(true);
  const [isMutatingStatus, setIsMutatingStatus] = React.useState(false);

  // Debounce search query
  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      setDebouncedSearch(searchInput.trim());
      setPage(1);
    }, 260);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

  // Load paginated users
  React.useEffect(() => {
    const controller = new AbortController();
    const { sort_by, sort_dir } = parseSortKey(sortKey);

    usersApi
      .list(
        {
          page,
          per_page: 20,
          role: roleFilter,
          status: statusFilter,
          search: debouncedSearch || undefined,
          sort_by,
          sort_dir,
        },
        controller.signal,
      )
      .then((res) => {
        setUsers(res.data);
        setPagination(res.pagination);
        setListError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setListError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) {
          setIsLoadingList(false);
        }
      });

    return () => controller.abort();
  }, [page, roleFilter, statusFilter, debouncedSearch, sortKey, reloadTick]);

  // Load server-wide account stats
  React.useEffect(() => {
    const controller = new AbortController();

    usersApi
      .stats(controller.signal)
      .then((res) => {
        setStats(res.data);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
      })
      .finally(() => {
        if (!controller.signal.aborted) {
          setIsLoadingStats(false);
        }
      });

    return () => controller.abort();
  }, [reloadTick]);

  function triggerReload() {
    setIsLoadingList(true);
    setReloadTick((n) => n + 1);
  }

  function openStatusModal(state: StatusModalState) {
    setModalReason("");
    setModalNotify(true);
    setStatusModal(state);
  }

  const selectableOnPage = React.useMemo(
    () => users.filter((u) => u.id !== currentAdmin?.id),
    [users, currentAdmin?.id],
  );

  const selectedRecordsOnPage = React.useMemo(
    () => selectableOnPage.filter((u) => selectedIds.has(u.id)),
    [selectableOnPage, selectedIds],
  );

  const allOnPageSelected =
    selectableOnPage.length > 0 &&
    selectableOnPage.every((u) => selectedIds.has(u.id));
  const someOnPageSelected =
    selectedRecordsOnPage.length > 0 && !allOnPageSelected;

  function toggleSelectAll() {
    if (allOnPageSelected) {
      setSelectedIds(new Set());
    } else {
      setSelectedIds(new Set(selectableOnPage.map((u) => u.id)));
    }
  }

  function toggleSelectRow(id: string) {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  async function handleConfirmStatusModal() {
    if (!statusModal) return;
    setIsMutatingStatus(true);
    try {
      const reason = modalReason.trim() || undefined;
      if (statusModal.mode === "single") {
        const record = statusModal.records[0];
        await usersApi.updateStatus(record.id, {
          status: statusModal.targetStatus,
          reason,
          notify_user: modalNotify,
        });
        toast({
          variant: "success",
          title: `Account marked ${statusModal.targetStatus}`,
          description:
            statusModal.targetStatus === "suspended"
              ? `${record.email} was suspended and all active sessions were revoked.`
              : statusModal.targetStatus === "pending"
                ? `${record.email} requires email verification before signing in.`
                : `${record.email} is now active.`,
        });
      } else {
        const res = await usersApi.bulkUpdateStatus({
          user_ids: statusModal.records.map((r) => r.id),
          status: statusModal.targetStatus,
          reason,
          notify_user: modalNotify,
        });
        toast({
          variant: "success",
          title: "Bulk status updated",
          description: res.data.message,
        });
        setSelectedIds(new Set());
      }
      setStatusModal(null);
      triggerReload();
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Status update failed",
        description: getErrorMessage(err),
      });
    } finally {
      setIsMutatingStatus(false);
    }
  }

  async function handleSendPasswordReset(record: UserRecord) {
    try {
      const res = await usersApi.sendPasswordReset(record.id, {
        revoke_sessions: false,
      });
      toast({
        variant: res.data.email_sent ? "success" : "warning",
        title: res.data.email_sent
          ? "Password reset email sent"
          : "Reset token generated",
        description: res.data.message,
      });
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Unable to send reset email",
        description: getErrorMessage(err),
      });
    }
  }

  async function handleResendVerification(record: UserRecord) {
    try {
      const res = await usersApi.resendVerification(record.id);
      toast({
        variant: res.data.email_sent ? "success" : "warning",
        title: "Verification email dispatched",
        description: res.data.message,
      });
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Unable to resend verification",
        description: getErrorMessage(err),
      });
    }
  }

  async function handleRevokeRowSessions(record: UserRecord) {
    try {
      const res = await usersApi.revokeSessions(record.id);
      toast({
        variant: "success",
        title: "Sessions revoked",
        description: `${record.full_name}: ${res.data.message}`,
      });
      triggerReload();
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Failed to revoke sessions",
        description: getErrorMessage(err),
      });
    }
  }

  const statTiles = [
    {
      label: "Total Accounts",
      value: stats?.total ?? 0,
      sub: stats
        ? `${stats.customers} customers · ${stats.admins} admins`
        : "—",
    },
    {
      label: "Active",
      value: stats?.active ?? 0,
      sub: "Verified & authorized",
    },
    {
      label: "Pending Verification",
      value: stats?.pending ?? 0,
      sub: "Awaiting email confirmation",
    },
    {
      label: "Suspended",
      value: stats?.suspended ?? 0,
      sub: "Sessions & reset links revoked",
    },
  ];

  const hasFilters = Boolean(searchInput || roleFilter || statusFilter);

  return (
    <div className="space-y-8">
      <PageHeader
        title="Customers & Accounts"
        description="Manage customer and administrator accounts, trigger Resend password resets, inspect active sessions and audit activity, and control account status."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <Button
              type="button"
              variant="secondary"
              size="sm"
              leftIcon={<RefreshCw className="h-3.5 w-3.5" />}
              onClick={triggerReload}
            >
              Refresh
            </Button>
            <Button
              type="button"
              size="sm"
              leftIcon={<UserPlus className="h-4 w-4" />}
              onClick={() => setCreateOpen(true)}
            >
              New Account
            </Button>
          </div>
        }
      />

      <Tabs
        value={view}
        onValueChange={(next) => setView(next as "accounts" | "bidders")}
        options={[
          { value: "accounts", label: "Accounts" },
          { value: "bidders", label: "Bidder Names & Offline Bidders" },
        ]}
      />

      {view === "bidders" ? <BiddersPanel /> : null}

      {view === "accounts" ? (
        <>
          {/* Borderless tonal summary strip */}
          <SmoothReveal
            isLoading={isLoadingStats}
            skeleton={
              <div className="grid grid-cols-2 gap-1.5 lg:grid-cols-4">
                {[1, 2, 3, 4].map((tile) => (
                  <div key={tile} className="space-y-2 bg-muted p-4">
                    <Skeleton className="h-3 w-24" />
                    <Skeleton className="h-7 w-14" />
                    <Skeleton className="h-3 w-32" />
                  </div>
                ))}
              </div>
            }
          >
            <div className="grid grid-cols-2 gap-1.5 lg:grid-cols-4">
              {statTiles.map((tile) => (
                <div key={tile.label} className="bg-muted p-4 sm:p-5">
                  <p className="text-xs font-medium text-muted-foreground">
                    {tile.label}
                  </p>
                  <p className="mt-1.5 tabular-nums text-2xl font-semibold tracking-[-0.025em] text-foreground">
                    {tile.value.toLocaleString()}
                  </p>
                  <p className="mt-1 text-[11px] text-muted-foreground">
                    {tile.sub}
                  </p>
                </div>
              ))}
            </div>
          </SmoothReveal>

          {/* Status quick-filter tabs */}
          <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <Tabs
              options={[
                { value: "", label: "All", count: stats?.total },
                { value: "active", label: "Active", count: stats?.active },
                { value: "pending", label: "Pending", count: stats?.pending },
                { value: "suspended", label: "Suspended", count: stats?.suspended },
              ]}
              value={statusFilter}
              onValueChange={(next) => {
                setIsLoadingList(true);
                setStatusFilter(next as UserStatus | "");
                setSelectedIds(new Set());
                setPage(1);
              }}
            />
          </div>

          {/* Bulk action bar when rows are selected */}
          {selectedRecordsOnPage.length > 0 ? (
            <div className="flex flex-col gap-3 bg-primary-soft p-4 sm:flex-row sm:items-center sm:justify-between">
              <p className="text-sm font-medium text-foreground">
                <span className="tabular-nums font-semibold text-primary">
                  {selectedRecordsOnPage.length}
                </span>{" "}
                account{selectedRecordsOnPage.length === 1 ? "" : "s"} selected
              </p>
              <div className="flex flex-wrap items-center gap-2">
                <Button
                  type="button"
                  size="sm"
                  variant="secondary"
                  leftIcon={<CheckCircle2 className="h-3.5 w-3.5" />}
                  onClick={() =>
                    openStatusModal({
                      mode: "bulk",
                      records: selectedRecordsOnPage,
                      targetStatus: "active",
                    })
                  }
                >
                  Activate
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="secondary"
                  leftIcon={<KeyRound className="h-3.5 w-3.5" />}
                  onClick={() =>
                    openStatusModal({
                      mode: "bulk",
                      records: selectedRecordsOnPage,
                      targetStatus: "pending",
                    })
                  }
                >
                  Require Re-verification
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="destructive"
                  leftIcon={<ShieldBan className="h-3.5 w-3.5" />}
                  onClick={() =>
                    openStatusModal({
                      mode: "bulk",
                      records: selectedRecordsOnPage,
                      targetStatus: "suspended",
                    })
                  }
                >
                  Suspend
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  leftIcon={<X className="h-3.5 w-3.5" />}
                  onClick={() => setSelectedIds(new Set())}
                >
                  Clear
                </Button>
              </div>
            </div>
          ) : null}

          <ApiErrorBanner error={listError} />

          <DataTableShell
            isLoading={isLoadingList}
            isEmpty={!isLoadingList && users.length === 0}
            emptyTitle={
              hasFilters ? "No matching accounts" : "No accounts registered yet"
            }
            emptyDescription={
              hasFilters
                ? "Adjust or clear your search and filters to view accounts."
                : "Create a customer or administrator account to grant portal access."
            }
            emptyAction={
              hasFilters ? (
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  onClick={() => {
                    setSearchInput("");
                    setDebouncedSearch("");
                    setRoleFilter("");
                    setStatusFilter("");
                    setSelectedIds(new Set());
                    setPage(1);
                    setIsLoadingList(true);
                  }}
                >
                  Clear filters
                </Button>
              ) : (
                <Button
                  type="button"
                  size="sm"
                  leftIcon={<UserPlus className="h-4 w-4" />}
                  onClick={() => setCreateOpen(true)}
                >
                  Create first customer
                </Button>
              )
            }
            pagination={pagination}
            onPageChange={(nextPage) => {
              setIsLoadingList(true);
              setSelectedIds(new Set());
              setPage(nextPage);
            }}
            toolbar={
              <div className="flex w-full flex-col gap-2.5 sm:flex-row sm:items-center">
                <div className="flex-1">
                  <Input
                    type="search"
                    aria-label="Search accounts"
                    placeholder="Search by name, email, username, or company…"
                    sanitizer="search"
                    clearable
                    leftAddon={<Search className="h-4 w-4" />}
                    value={searchInput}
                    onValueChange={setSearchInput}
                  />
                </div>
                <div className="grid grid-cols-2 gap-2.5 sm:flex sm:w-auto">
                  <div className="sm:w-40">
                    <Select
                      ariaLabel="Filter by role"
                      options={ROLE_FILTER_OPTIONS}
                      value={roleFilter}
                      onValueChange={(next) => {
                        setIsLoadingList(true);
                        setRoleFilter(next as UserRole | "");
                        setSelectedIds(new Set());
                        setPage(1);
                      }}
                    />
                  </div>
                  <div className="sm:w-44">
                    <Select
                      ariaLabel="Sort accounts"
                      options={SORT_OPTIONS}
                      value={sortKey}
                      onValueChange={(next) => {
                        setIsLoadingList(true);
                        setSortKey(next as SortKey);
                        setPage(1);
                      }}
                    />
                  </div>
                </div>
              </div>
            }
          >
            {/* Desktop borderless full-bleed table */}
            <div className="hidden md:block">
              <table className="w-full text-left text-sm">
                <thead>
                  <tr className="bg-muted text-xs font-medium text-muted-foreground">
                    <th className="w-10 px-4 py-3">
                      <Checkbox
                        checked={allOnPageSelected}
                        indeterminate={someOnPageSelected}
                        disabled={selectableOnPage.length === 0}
                        onCheckedChange={toggleSelectAll}
                      />
                    </th>
                    <th className="px-4 py-3">Account</th>
                    <th className="px-4 py-3">Company</th>
                    <th className="px-4 py-3">Role</th>
                    <th className="px-4 py-3">Status</th>
                    <th className="px-4 py-3">Sessions</th>
                    <th className="px-4 py-3">Last Sign In</th>
                    <th className="px-4 py-3 text-right">Actions</th>
                  </tr>
                </thead>
                <tbody>
                  {users.map((record, idx) => {
                    const isSelf = currentAdmin?.id === record.id;
                    const isSelected = selectedIds.has(record.id);
                    const toggleTarget: UserStatus =
                      record.status === "suspended" ? "active" : "suspended";

                    return (
                      <tr
                        key={record.id}
                        className={
                          isSelected
                            ? "bg-primary-soft transition-colors"
                            : idx % 2 === 1
                              ? "bg-muted transition-colors hover:bg-secondary"
                              : "bg-background transition-colors hover:bg-secondary"
                        }
                      >
                        <td className="px-4 py-3.5">
                          <Checkbox
                            checked={isSelected}
                            disabled={isSelf}
                            onCheckedChange={() => toggleSelectRow(record.id)}
                          />
                        </td>
                        <td className="px-4 py-3.5">
                          <button
                            type="button"
                            onClick={() => setInspectUserId(record.id)}
                            className="flex items-center gap-3 text-left"
                          >
                            <Avatar name={record.full_name} size="sm" />
                            <div className="min-w-0">
                              <div className="flex items-center gap-1.5">
                                <p className="truncate font-medium text-foreground">
                                  {record.full_name}
                                </p>
                                {record.must_change_password ? (
                                  <Badge variant="warning">Rotate pwd</Badge>
                                ) : null}
                              </div>
                              <p className="truncate text-xs text-muted-foreground">
                                {record.email}
                                {record.username ? ` · @${record.username}` : ""}
                              </p>
                            </div>
                          </button>
                        </td>
                        <td className="px-4 py-3.5 text-muted-foreground">
                          {record.company_name || "—"}
                        </td>
                        <td className="px-4 py-3.5">
                          <Badge
                            variant={
                              record.role === "admin" ? "default" : "secondary"
                            }
                          >
                            {record.role}
                          </Badge>
                        </td>
                        <td className="px-4 py-3.5">
                          <div className="space-y-0.5">
                            <Badge
                              variant={statusBadgeVariant(record.status)}
                              dot
                            >
                              {record.status}
                            </Badge>
                            {record.status_reason ? (
                              <p className="max-w-[180px] truncate text-[11px] text-muted-foreground">
                                {record.status_reason}
                              </p>
                            ) : null}
                          </div>
                        </td>
                        <td className="px-4 py-3.5 tabular-nums text-muted-foreground">
                          {record.active_session_count}
                        </td>
                        <td className="px-4 py-3.5 tabular-nums text-xs text-muted-foreground">
                          {formatDateShort(record.last_login_at)}
                        </td>
                        <td className="px-4 py-3.5 text-right">
                          <DropdownMenu
                            align="right"
                            label={record.full_name}
                            trigger={
                              <button
                                type="button"
                                aria-label={`Actions for ${record.full_name}`}
                                className="inline-flex h-8 w-8 items-center justify-center rounded-none bg-secondary text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                              >
                                <MoreHorizontal className="h-4 w-4" />
                              </button>
                            }
                            items={[
                              {
                                id: "inspect",
                                label: "Inspect, Sessions & Activity",
                                icon: <SlidersHorizontal className="h-4 w-4" />,
                                onSelect: () => setInspectUserId(record.id),
                              },
                              ...(record.status !== "suspended"
                                ? [
                                    {
                                      id: "send-reset",
                                      label: "Send Password Reset Email",
                                      icon: <Send className="h-4 w-4" />,
                                      onSelect: () => {
                                        void handleSendPasswordReset(record);
                                      },
                                    },
                                  ]
                                : []),
                              ...(!record.email_verified ||
                              record.status === "pending"
                                ? [
                                    {
                                      id: "resend-verify",
                                      label: "Resend Verification Email",
                                      icon: <MailCheck className="h-4 w-4" />,
                                      onSelect: () => {
                                        void handleResendVerification(record);
                                      },
                                    },
                                  ]
                                : []),
                              ...(record.status === "pending"
                                ? [
                                    {
                                      id: "approve",
                                      label: "Approve & Activate",
                                      icon: <CheckCircle2 className="h-4 w-4" />,
                                      onSelect: () =>
                                        openStatusModal({
                                          mode: "single",
                                          records: [record],
                                          targetStatus: "active",
                                        }),
                                    },
                                  ]
                                : []),
                              ...(record.status === "active" && !isSelf
                                ? [
                                    {
                                      id: "require-reverify",
                                      label: "Require Email Re-verification",
                                      icon: <KeyRound className="h-4 w-4" />,
                                      onSelect: () =>
                                        openStatusModal({
                                          mode: "single",
                                          records: [record],
                                          targetStatus: "pending",
                                        }),
                                    },
                                  ]
                                : []),
                              {
                                id: "revoke",
                                label: `Revoke Sessions (${record.active_session_count})`,
                                icon: <LogOut className="h-4 w-4" />,
                                disabled: record.active_session_count === 0,
                                onSelect: () => {
                                  void handleRevokeRowSessions(record);
                                },
                              },
                              {
                                id: "toggle-status",
                                label:
                                  toggleTarget === "suspended"
                                    ? "Suspend Account"
                                    : "Reactivate Account",
                                icon:
                                  toggleTarget === "suspended" ? (
                                    <ShieldBan className="h-4 w-4" />
                                  ) : (
                                    <CheckCircle2 className="h-4 w-4" />
                                  ),
                                destructive: toggleTarget === "suspended",
                                dividerBefore: true,
                                disabled: isSelf,
                                onSelect: () =>
                                  openStatusModal({
                                    mode: "single",
                                    records: [record],
                                    targetStatus: toggleTarget,
                                  }),
                              },
                            ]}
                          />
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>

            {/* Mobile borderless stacked list */}
            <div className="space-y-1.5 px-4 md:hidden">
              {users.map((record) => {
                const isSelf = currentAdmin?.id === record.id;
                const isSelected = selectedIds.has(record.id);

                return (
                  <div
                    key={record.id}
                    className={
                      isSelected
                        ? "flex items-start gap-3 bg-primary-soft p-4"
                        : "flex items-start gap-3 bg-muted p-4"
                    }
                  >
                    <div className="pt-1">
                      <Checkbox
                        checked={isSelected}
                        disabled={isSelf}
                        onCheckedChange={() => toggleSelectRow(record.id)}
                      />
                    </div>
                    <button
                      type="button"
                      onClick={() => setInspectUserId(record.id)}
                      className="flex min-w-0 flex-1 flex-col gap-2.5 text-left"
                    >
                      <div className="flex items-start justify-between gap-2">
                        <div className="flex min-w-0 items-center gap-2.5">
                          <Avatar name={record.full_name} size="sm" />
                          <div className="min-w-0">
                            <p className="truncate text-sm font-semibold text-foreground">
                              {record.full_name}
                            </p>
                            <p className="truncate text-xs text-muted-foreground">
                              {record.email}
                            </p>
                          </div>
                        </div>
                        <Badge variant={statusBadgeVariant(record.status)} dot>
                          {record.status}
                        </Badge>
                      </div>
                      <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
                        <div className="flex items-center gap-1.5">
                          <Badge
                            variant={
                              record.role === "admin" ? "default" : "secondary"
                            }
                          >
                            {record.role}
                          </Badge>
                          {record.must_change_password ? (
                            <Badge variant="warning">Rotate pwd</Badge>
                          ) : null}
                        </div>
                        <span className="tabular-nums">
                          {record.active_session_count} active ·{" "}
                          {formatDateShort(record.last_login_at)}
                        </span>
                      </div>
                    </button>
                  </div>
                );
              })}
            </div>
          </DataTableShell>
        </>
      ) : null}

      <CustomerCreateDialog
        open={createOpen}
        onOpenChange={setCreateOpen}
        onCreated={() => {
          setPage(1);
          triggerReload();
        }}
      />

      <CustomerDetailSheet
        userId={inspectUserId}
        currentAdminId={currentAdmin?.id}
        onClose={() => setInspectUserId(null)}
        onUserMutated={() => {
          triggerReload();
        }}
      />

      {/* Single & Bulk Account Status Transition Dialog */}
      <Dialog
        open={Boolean(statusModal)}
        onOpenChange={(open) => !open && setStatusModal(null)}
        title={
          statusModal
            ? statusModal.mode === "bulk"
              ? `Set ${statusModal.records.length} account(s) to ${statusModal.targetStatus}?`
              : statusModal.targetStatus === "suspended"
                ? "Suspend account?"
                : statusModal.targetStatus === "pending"
                  ? "Require email re-verification?"
                  : "Activate account?"
            : ""
        }
        description={
          statusModal
            ? statusModal.targetStatus === "suspended"
              ? "Immediately terminates all active sessions, invalidates unused reset tokens, and blocks sign in until reactivated."
              : statusModal.targetStatus === "pending"
                ? "Ends active sessions and requires fresh email confirmation before the user can sign in again."
                : "Restores verified portal access immediately."
            : undefined
        }
        footer={
          <>
            <Button
              type="button"
              variant="secondary"
              onClick={() => setStatusModal(null)}
            >
              Cancel
            </Button>
            <Button
              type="button"
              variant={
                statusModal?.targetStatus === "suspended"
                  ? "destructive"
                  : "default"
              }
              isLoading={isMutatingStatus}
              loadingText="Updating…"
              onClick={handleConfirmStatusModal}
            >
              Confirm {statusModal?.targetStatus}
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          {statusModal && statusModal.records.length === 1 ? (
            <p className="bg-muted px-3 py-2 text-xs text-muted-foreground">
              Account:{" "}
              <strong className="font-medium text-foreground">
                {statusModal.records[0].email}
              </strong>
            </p>
          ) : null}

          <FormField
            id="modal-status-reason"
            label="Reason (optional)"
            hint="Recorded in the immutable audit log and included in the Resend email notice if enabled."
          >
            <Textarea
              id="modal-status-reason"
              rows={3}
              maxLength={500}
              showCounter
              placeholder="Document why this account status is changing…"
              value={modalReason}
              onValueChange={setModalReason}
            />
          </FormField>

          <div className="bg-muted p-3">
            <Checkbox
              id="modal-notify-user"
              checked={modalNotify}
              onCheckedChange={setModalNotify}
              label={
                statusModal?.targetStatus === "pending"
                  ? "Send fresh email verification link via Resend"
                  : "Notify affected user(s) by email via Resend"
              }
            />
          </div>
        </div>
      </Dialog>
    </div>
  );
}
