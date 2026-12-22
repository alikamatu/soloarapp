"use client";

import * as React from "react";
import Link from "next/link";
import {
  Activity,
  ArrowUpRight,
  AtSign,
  Building2,
  CheckCircle2,
  KeyRound,
  Laptop,
  Lock,
  LogOut,
  Mail,
  MailCheck,
  RefreshCw,
  Save,
  Send,
  ShieldBan,
  User,
} from "lucide-react";
import { z } from "zod";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { PasswordInput } from "@/components/ui/password-input";
import { Select } from "@/components/ui/select";
import { Sheet } from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { useToast } from "@/components/ui/toast";
import { useValidatedField } from "@/hooks/use-field-validation";
import { getErrorMessage, isApiClientError } from "@/lib/api";
import { usersApi } from "@/lib/users";
import {
  emailSchema,
  fullNameSchema,
  optionalCompanySchema,
  optionalUsernameSchema,
  strongPasswordSchema,
} from "@/lib/validation";
import type {
  UserActivityRecord,
  UserRecord,
  UserRole,
  UserSessionRecord,
  UserStatus,
} from "@/types/domain";

const ROLE_OPTIONS = [
  { value: "customer", label: "Customer" },
  { value: "admin", label: "Administrator" },
];

const STATUS_OPTIONS = [
  {
    value: "active",
    label: "Active",
    description: "Verified and permitted to sign in and participate",
  },
  {
    value: "suspended",
    label: "Suspended",
    description: "Revokes all active sessions & reset links; blocks sign in",
  },
  {
    value: "pending",
    label: "Pending email verification",
    description: "Revokes sessions and requires fresh email confirmation",
  },
];

const optionalNewPasswordSchema = z
  .string()
  .refine(
    (v) => v.length === 0 || strongPasswordSchema.safeParse(v).success,
    "Password must be 12+ chars with uppercase, lowercase, number, and symbol",
  );

function formatDate(iso: string | null | undefined): string {
  if (!iso) return "Never";
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "—";
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(parsed);
}

function summarizeUserAgent(ua: string | null): string {
  if (!ua) return "Unknown browser or client";
  const browser = ua.includes("Edg/")
    ? "Edge"
    : ua.includes("Chrome/")
      ? "Chrome"
      : ua.includes("Firefox/")
        ? "Firefox"
        : ua.includes("Safari/")
          ? "Safari"
          : "Web Client";
  const os =
    ua.includes("Macintosh") || ua.includes("Mac OS")
      ? "macOS"
      : ua.includes("Windows")
        ? "Windows"
        : ua.includes("iPhone") || ua.includes("iPad")
          ? "iOS"
          : ua.includes("Android")
            ? "Android"
            : ua.includes("Linux")
              ? "Linux"
              : "Device";
  return `${browser} on ${os}`;
}

function formatActionLabel(action: string): string {
  return action
    .replace(/\./g, " · ")
    .replace(/_/g, " ")
    .replace(/\b\w/g, (ch) => ch.toUpperCase());
}

function actionBadgeVariant(action: string) {
  if (action.includes("failed") || action.includes("revoked")) {
    return "destructive" as const;
  }
  if (action.includes("status") || action.includes("reset")) {
    return "warning" as const;
  }
  if (action.includes("succeeded") || action.includes("verified") || action.includes("created")) {
    return "success" as const;
  }
  return "secondary" as const;
}

interface DetailEditorProps {
  record: UserRecord;
  currentAdminId: string | undefined;
  onUpdated: (user: UserRecord) => void;
}

function DetailEditor({
  record,
  currentAdminId,
  onUpdated,
}: DetailEditorProps) {
  const { toast } = useToast();
  const isSelf = currentAdminId === record.id;

  const [activeTab, setActiveTab] = React.useState("overview");

  // Overview / Edit fields
  const fullNameField = useValidatedField({
    initialValue: record.full_name,
    schema: fullNameSchema,
    sanitizer: "text",
  });
  const emailField = useValidatedField({
    initialValue: record.email,
    schema: emailSchema,
    sanitizer: "email",
  });
  const usernameField = useValidatedField({
    initialValue: record.username ?? "",
    schema: optionalUsernameSchema,
    sanitizer: "username",
  });
  const companyField = useValidatedField({
    initialValue: record.company_name ?? "",
    schema: optionalCompanySchema,
    sanitizer: "text",
  });
  const newPasswordField = useValidatedField({
    initialValue: "",
    schema: optionalNewPasswordSchema,
    sanitizer: "none",
  });

  const [role, setRole] = React.useState<UserRole>(record.role);
  const [mustChangePassword, setMustChangePassword] = React.useState(
    record.must_change_password,
  );
  const [submitError, setSubmitError] = React.useState<unknown>(null);
  const [isSaving, setIsSaving] = React.useState(false);

  // Admin password reset & verification actions
  const [resetRevokesSessions, setResetRevokesSessions] = React.useState(true);
  const [sendingReset, setSendingReset] = React.useState(false);
  const [resendingVerify, setResendingVerify] = React.useState(false);

  // Status manager state
  const [targetStatus, setTargetStatus] = React.useState<UserStatus>(
    record.status,
  );
  const [statusReason, setStatusReason] = React.useState(
    record.status_reason ?? "",
  );
  const [notifyUser, setNotifyUser] = React.useState(true);
  const [statusError, setStatusError] = React.useState<unknown>(null);
  const [isUpdatingStatus, setIsUpdatingStatus] = React.useState(false);

  // Active sessions tab data
  const [sessions, setSessions] = React.useState<UserSessionRecord[]>([]);
  const [sessionsLoading, setSessionsLoading] = React.useState(true);
  const [sessionsError, setSessionsError] = React.useState<unknown>(null);
  const [sessionsTick, setSessionsTick] = React.useState(0);
  const [revokingSingleId, setRevokingSingleId] = React.useState<string | null>(
    null,
  );
  const [isRevokingAll, setIsRevokingAll] = React.useState(false);

  // Activity tab data
  const [activity, setActivity] = React.useState<UserActivityRecord[]>([]);
  const [activityLoading, setActivityLoading] = React.useState(true);
  const [activityError, setActivityError] = React.useState<unknown>(null);
  const [activityTick, setActivityTick] = React.useState(0);

  React.useEffect(() => {
    if (activeTab !== "security") return;
    const controller = new AbortController();

    usersApi
      .listSessions(record.id, controller.signal)
      .then((res) => {
        setSessions(res.data);
        setSessionsError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setSessionsError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) {
          setSessionsLoading(false);
        }
      });

    return () => controller.abort();
  }, [activeTab, record.id, sessionsTick]);

  React.useEffect(() => {
    if (activeTab !== "activity") return;
    const controller = new AbortController();

    usersApi
      .listActivity(record.id, 30, controller.signal)
      .then((res) => {
        setActivity(res.data);
        setActivityError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setActivityError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) {
          setActivityLoading(false);
        }
      });

    return () => controller.abort();
  }, [activeTab, record.id, activityTick]);

  async function handleSave(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSubmitError(null);

    const nameRes = fullNameField.validate();
    const emailRes = emailField.validate();
    const usernameRes = usernameField.validate();
    const companyRes = companyField.validate();
    const passwordRes = newPasswordField.validate();

    if (
      !nameRes.valid ||
      !emailRes.valid ||
      !usernameRes.valid ||
      !companyRes.valid ||
      !passwordRes.valid
    ) {
      return;
    }

    setIsSaving(true);
    try {
      const response = await usersApi.update(record.id, {
        full_name: nameRes.value!,
        email: emailRes.value!,
        username: usernameRes.value ?? "",
        company_name: companyRes.value ?? "",
        role,
        new_password: passwordRes.value || undefined,
        must_change_password: mustChangePassword,
      });

      newPasswordField.reset("");
      toast({
        variant: "success",
        title: "Account updated",
        description: `Saved changes for ${response.data.full_name}.`,
      });
      onUpdated(response.data);
    } catch (err) {
      if (isApiClientError(err) && err.fields.length > 0) {
        const mapped = err.getFieldErrors();
        if (mapped.full_name) fullNameField.setExternalError(mapped.full_name);
        if (mapped.email) emailField.setExternalError(mapped.email);
        if (mapped.username) usernameField.setExternalError(mapped.username);
        if (mapped.company_name) {
          companyField.setExternalError(mapped.company_name);
        }
        if (mapped.new_password) {
          newPasswordField.setExternalError(mapped.new_password);
        }
      }
      setSubmitError(err);
    } finally {
      setIsSaving(false);
    }
  }

  async function handleSendPasswordReset() {
    setSendingReset(true);
    try {
      const res = await usersApi.sendPasswordReset(record.id, {
        revoke_sessions: resetRevokesSessions,
      });
      toast({
        variant: res.data.email_sent ? "success" : "warning",
        title: res.data.email_sent
          ? "Password reset email sent"
          : "Reset token generated",
        description: res.data.message,
      });
      const refreshed = await usersApi.get(record.id);
      onUpdated(refreshed.data);
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Unable to send reset email",
        description: getErrorMessage(err),
      });
    } finally {
      setSendingReset(false);
    }
  }

  async function handleResendVerification() {
    setResendingVerify(true);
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
    } finally {
      setResendingVerify(false);
    }
  }

  async function handleApplyStatus(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setStatusError(null);
    setIsUpdatingStatus(true);
    try {
      const response = await usersApi.updateStatus(record.id, {
        status: targetStatus,
        reason: statusReason.trim() || undefined,
        notify_user: notifyUser,
      });
      toast({
        variant: "success",
        title: `Account marked ${targetStatus}`,
        description:
          targetStatus === "suspended"
            ? `${response.data.email} was suspended and active sessions were revoked.`
            : targetStatus === "pending"
              ? `${response.data.email} requires email re-verification before signing in.`
              : `${response.data.email} is now active.`,
      });
      setSessionsLoading(true);
      setSessionsTick((n) => n + 1);
      onUpdated(response.data);
    } catch (err) {
      setStatusError(err);
      toast({
        variant: "destructive",
        title: "Status update failed",
        description: getErrorMessage(err),
      });
    } finally {
      setIsUpdatingStatus(false);
    }
  }

  async function handleRevokeSingleSession(sessionId: string) {
    setRevokingSingleId(sessionId);
    try {
      await usersApi.revokeSingleSession(record.id, sessionId);
      setSessions((prev) => prev.filter((s) => s.id !== sessionId));
      toast({
        variant: "success",
        title: "Session revoked",
        description: "The selected device has been signed out.",
      });
      const refreshed = await usersApi.get(record.id);
      onUpdated(refreshed.data);
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Unable to revoke session",
        description: getErrorMessage(err),
      });
    } finally {
      setRevokingSingleId(null);
    }
  }

  async function handleRevokeAllSessions() {
    setIsRevokingAll(true);
    try {
      const response = await usersApi.revokeSessions(record.id);
      setSessions([]);
      toast({
        variant: "success",
        title: "All sessions revoked",
        description: response.data.message,
      });
      const refreshed = await usersApi.get(record.id);
      onUpdated(refreshed.data);
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Unable to revoke sessions",
        description: getErrorMessage(err),
      });
    } finally {
      setIsRevokingAll(false);
    }
  }

  return (
    <div className="space-y-5">
      {/* Header identity summary */}
      <div className="space-y-3 bg-muted p-4">
        <div className="flex flex-wrap items-center gap-2">
          <Badge variant={record.role === "admin" ? "default" : "secondary"}>
            {record.role}
          </Badge>
          <Badge
            variant={
              record.status === "active"
                ? "success"
                : record.status === "suspended"
                  ? "destructive"
                  : "warning"
            }
            dot
          >
            {record.status}
          </Badge>
          <Badge variant={record.email_verified ? "info" : "warning"}>
            {record.email_verified ? "Email verified" : "Unverified"}
          </Badge>
          {record.must_change_password ? (
            <Badge variant="warning">Password reset required</Badge>
          ) : null}
          {isSelf ? <Badge variant="secondary">Your account</Badge> : null}
        </div>

        <div className="grid grid-cols-2 gap-3 text-xs">
          <div>
            <p className="text-muted-foreground">Active sessions</p>
            <p className="mt-0.5 tabular-nums font-semibold text-foreground">
              {record.active_session_count}
            </p>
          </div>
          <div>
            <p className="text-muted-foreground">Last sign in</p>
            <p className="mt-0.5 tabular-nums font-medium text-foreground">
              {formatDate(record.last_login_at)}
            </p>
          </div>
          <div>
            <p className="text-muted-foreground">Created</p>
            <p className="mt-0.5 tabular-nums font-medium text-foreground">
              {formatDate(record.created_at)}
            </p>
          </div>
          <div>
            <p className="text-muted-foreground">Terms accepted</p>
            <p className="mt-0.5 tabular-nums font-medium text-foreground">
              {record.terms_accepted_at
                ? formatDate(record.terms_accepted_at)
                : "Admin provisioned"}
            </p>
          </div>
        </div>

        {record.status_reason || record.status_changed_at ? (
          <div className="bg-background p-3 text-xs">
            <p className="font-medium text-foreground">
              Latest status note
              {record.status_changed_by_email
                ? ` · ${record.status_changed_by_email}`
                : ""}
            </p>
            {record.status_reason ? (
              <p className="mt-1 text-muted-foreground">
                {record.status_reason}
              </p>
            ) : null}
            {record.status_changed_at ? (
              <p className="mt-1 tabular-nums text-[11px] text-muted-foreground">
                Updated {formatDate(record.status_changed_at)}
              </p>
            ) : null}
          </div>
        ) : null}
      </div>

      {/* 3-tab borderless switcher */}
      <Tabs
        options={[
          { value: "overview", label: "Profile & Reset" },
          {
            value: "security",
            label: "Status & Sessions",
            count: record.active_session_count,
          },
          { value: "activity", label: "Activity" },
        ]}
        value={activeTab}
        onValueChange={(next) => {
          if (next === "security") setSessionsLoading(true);
          if (next === "activity") setActivityLoading(true);
          setActiveTab(next);
        }}
        className="w-full"
      />

      {activeTab === "overview" ? (
        <div className="space-y-6">
          {/* Quick Resend email actions */}
          <div className="space-y-3 bg-muted p-4">
            <h3 className="text-xs font-semibold uppercase tracking-[0.06em] text-muted-foreground">
              Resend Recovery & Verification
            </h3>
            {record.status === "suspended" ? (
              <p className="text-xs text-muted-foreground">
                Reactivate this account in the Status & Sessions tab before
                sending password reset or verification emails.
              </p>
            ) : (
              <div className="space-y-3">
                <Checkbox
                  id="reset-revoke-sessions"
                  checked={resetRevokesSessions}
                  onCheckedChange={setResetRevokesSessions}
                  label="Sign out active sessions when sending reset link"
                />
                <div className="flex flex-col gap-2">
                  <Button
                    type="button"
                    variant="secondary"
                    leftIcon={<Send className="h-4 w-4" />}
                    isLoading={sendingReset}
                    loadingText="Sending reset link…"
                    onClick={handleSendPasswordReset}
                    className="w-full justify-start"
                  >
                    Send password reset email via Resend
                  </Button>
                  {!record.email_verified || record.status === "pending" ? (
                    <Button
                      type="button"
                      variant="outline"
                      leftIcon={<MailCheck className="h-4 w-4" />}
                      isLoading={resendingVerify}
                      loadingText="Sending verification…"
                      onClick={handleResendVerification}
                      className="w-full justify-start"
                    >
                      Resend email verification link via Resend
                    </Button>
                  ) : null}
                </div>
              </div>
            )}
          </div>

          <form onSubmit={handleSave} className="space-y-4" noValidate>
            <ApiErrorBanner error={submitError} />

            <FormField
              id="edit-full-name"
              label="Full name"
              required
              state={fullNameField.state}
              error={fullNameField.error}
            >
              <Input
                id="edit-full-name"
                name="full_name"
                type="text"
                sanitizer="text"
                leftAddon={<User className="h-4 w-4" />}
                validationState={fullNameField.state}
                value={fullNameField.value}
                onValueChange={fullNameField.onChange}
                onBlur={fullNameField.onBlur}
              />
            </FormField>

            <FormField
              id="edit-email"
              label="Email address"
              required
              state={emailField.state}
              error={emailField.error}
            >
              <Input
                id="edit-email"
                name="email"
                type="email"
                sanitizer="email"
                leftAddon={<Mail className="h-4 w-4" />}
                validationState={emailField.state}
                value={emailField.value}
                onValueChange={emailField.onChange}
                onBlur={emailField.onBlur}
              />
            </FormField>

            <FormField
              id="edit-username"
              label="Username"
              hint="Optional (3–32 chars)"
              state={
                usernameField.value.length > 0 ? usernameField.state : "idle"
              }
              error={usernameField.error}
            >
              <Input
                id="edit-username"
                name="username"
                type="text"
                sanitizer="username"
                clearable
                leftAddon={<AtSign className="h-4 w-4" />}
                validationState={
                  usernameField.value.length > 0 ? usernameField.state : "idle"
                }
                value={usernameField.value}
                onValueChange={usernameField.onChange}
                onBlur={usernameField.onBlur}
              />
            </FormField>

            <FormField
              id="edit-company"
              label="Company name"
              hint="Optional"
              state={
                companyField.value.length > 0 ? companyField.state : "idle"
              }
              error={companyField.error}
            >
              <Input
                id="edit-company"
                name="company_name"
                type="text"
                sanitizer="text"
                clearable
                leftAddon={<Building2 className="h-4 w-4" />}
                validationState={
                  companyField.value.length > 0 ? companyField.state : "idle"
                }
                value={companyField.value}
                onValueChange={companyField.onChange}
                onBlur={companyField.onBlur}
              />
            </FormField>

            <FormField
              id="edit-role"
              label="Account role"
              hint={
                isSelf
                  ? "You cannot demote your own administrator role."
                  : "Changing a role revokes the user's active sessions."
              }
            >
              <Select
                id="edit-role"
                ariaLabel="Account role"
                options={ROLE_OPTIONS}
                value={role}
                disabled={isSelf}
                onValueChange={(next) => {
                  if (next === "admin" || next === "customer") setRole(next);
                }}
              />
            </FormField>

            <FormField
              id="edit-new-password"
              label="Set temporary password"
              hint="Leave blank to keep the current password"
              state={
                newPasswordField.value.length > 0
                  ? newPasswordField.state
                  : "idle"
              }
              error={newPasswordField.error}
            >
              <PasswordInput
                id="edit-new-password"
                name="new_password"
                autoComplete="new-password"
                placeholder="Optional new strong password"
                showStrength
                leftAddon={<Lock className="h-4 w-4" />}
                validationState={
                  newPasswordField.value.length > 0
                    ? newPasswordField.state
                    : "idle"
                }
                value={newPasswordField.value}
                onValueChange={newPasswordField.onChange}
                onBlur={newPasswordField.onBlur}
              />
            </FormField>

            <div className="bg-muted p-3">
              <Checkbox
                id="edit-must-change-password"
                checked={mustChangePassword}
                onCheckedChange={setMustChangePassword}
                label="Require password change at next sign-in"
                description="User will be directed to Settings to choose a new password."
              />
            </div>

            <Button
              type="submit"
              className="w-full"
              leftIcon={<Save className="h-4 w-4" />}
              isLoading={isSaving}
              loadingText="Saving changes…"
            >
              Save changes
            </Button>
          </form>
        </div>
      ) : activeTab === "security" ? (
        <div className="space-y-6">
          {/* Account status transition form */}
          <form
            onSubmit={handleApplyStatus}
            className="space-y-4 bg-muted p-4"
            noValidate
          >
            <div className="space-y-1">
              <h3 className="text-xs font-semibold uppercase tracking-[0.06em] text-muted-foreground">
                Account Status Management
              </h3>
              <p className="text-xs text-muted-foreground">
                Update account access state with an audit-logged reason and
                optional Resend notification.
              </p>
            </div>

            <ApiErrorBanner error={statusError} />

            <FormField id="detail-status" label="Account status">
              <Select
                id="detail-status"
                ariaLabel="Account status"
                options={STATUS_OPTIONS}
                value={targetStatus}
                disabled={isSelf}
                onValueChange={(next) => {
                  if (
                    next === "active" ||
                    next === "suspended" ||
                    next === "pending"
                  ) {
                    setTargetStatus(next);
                  }
                }}
              />
            </FormField>

            <FormField
              id="detail-status-reason"
              label="Status change reason"
              hint="Recorded in the immutable audit log and optionally shared in the email notice"
            >
              <Textarea
                id="detail-status-reason"
                rows={3}
                maxLength={500}
                showCounter
                disabled={isSelf}
                placeholder="e.g., Suspicious login activity, onboarding verified, or requested email re-verification…"
                value={statusReason}
                onValueChange={setStatusReason}
              />
            </FormField>

            <Checkbox
              id="detail-notify-user"
              checked={notifyUser}
              disabled={isSelf}
              onCheckedChange={setNotifyUser}
              label={
                targetStatus === "pending"
                  ? "Send fresh email verification link via Resend"
                  : "Notify user by email via Resend"
              }
            />

            {isSelf ? (
              <p className="text-xs text-muted-foreground">
                Self-suspension is disabled to prevent administrator lockout.
              </p>
            ) : (
              <Button
                type="submit"
                variant={
                  targetStatus === "suspended" ? "destructive" : "default"
                }
                leftIcon={
                  targetStatus === "suspended" ? (
                    <ShieldBan className="h-4 w-4" />
                  ) : targetStatus === "pending" ? (
                    <KeyRound className="h-4 w-4" />
                  ) : (
                    <CheckCircle2 className="h-4 w-4" />
                  )
                }
                isLoading={isUpdatingStatus}
                loadingText="Updating status…"
                className="w-full"
              >
                Apply {targetStatus} status
              </Button>
            )}
          </form>

          {/* Live active sessions manager */}
          <div className="space-y-3 bg-muted p-4">
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-xs font-semibold uppercase tracking-[0.06em] text-muted-foreground">
                Active Sessions ({sessions.length})
              </h3>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                leftIcon={<RefreshCw className="h-3 w-3" />}
                onClick={() => {
                  setSessionsLoading(true);
                  setSessionsTick((n) => n + 1);
                }}
              >
                Refresh
              </Button>
            </div>

            <ApiErrorBanner error={sessionsError} />

            <SmoothReveal
              isLoading={sessionsLoading}
              skeleton={
                <div className="space-y-2">
                  <Skeleton className="h-14 w-full" />
                  <Skeleton className="h-14 w-full" />
                </div>
              }
            >
              {sessions.length === 0 ? (
                <p className="bg-background p-3 text-xs text-muted-foreground">
                  No active sessions for this user.
                </p>
              ) : (
                <div className="space-y-1.5">
                  {sessions.map((session) => (
                    <div
                      key={session.id}
                      className="flex items-start justify-between gap-3 bg-background p-3"
                    >
                      <div className="flex min-w-0 items-start gap-2.5">
                        <Laptop className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
                        <div className="min-w-0 space-y-0.5">
                          <div className="flex flex-wrap items-center gap-1.5">
                            <p className="truncate text-xs font-medium text-foreground">
                              {summarizeUserAgent(session.user_agent)}
                            </p>
                            {session.is_current ? (
                              <Badge variant="success">Current</Badge>
                            ) : null}
                          </div>
                          <p className="text-[11px] tabular-nums text-muted-foreground">
                            {session.ip_address ?? "Local"} · Signed in{" "}
                            {formatDate(session.created_at)}
                          </p>
                          <p className="text-[11px] tabular-nums text-muted-foreground">
                            Expires {formatDate(session.expires_at)}
                          </p>
                        </div>
                      </div>
                      <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        isLoading={revokingSingleId === session.id}
                        loadingText="…"
                        onClick={() => {
                          void handleRevokeSingleSession(session.id);
                        }}
                      >
                        Revoke
                      </Button>
                    </div>
                  ))}
                </div>
              )}
            </SmoothReveal>

            <Button
              type="button"
              variant="destructive"
              leftIcon={<LogOut className="h-4 w-4" />}
              isLoading={isRevokingAll}
              loadingText="Revoking all…"
              disabled={sessions.length === 0}
              onClick={handleRevokeAllSessions}
              className="w-full"
            >
              Revoke all active sessions
            </Button>
          </div>
        </div>
      ) : (
        /* Immutable audit activity timeline */
        <div className="space-y-3">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-[0.06em] text-muted-foreground">
              <Activity className="h-3.5 w-3.5" />
              <span>Immutable Audit Activity</span>
            </div>
            <div className="flex items-center gap-1.5">
              <Link
                href={`/admin/audit-logs?actor_user_id=${record.id}`}
                className="inline-flex min-h-[34px] items-center gap-1 bg-secondary px-2.5 text-xs font-medium text-foreground transition-colors hover:bg-accent"
              >
                Full Audit Logs
                <ArrowUpRight className="h-3.5 w-3.5" />
              </Link>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                leftIcon={<RefreshCw className="h-3 w-3" />}
                onClick={() => {
                  setActivityLoading(true);
                  setActivityTick((n) => n + 1);
                }}
              >
                Refresh
              </Button>
            </div>
          </div>

          <ApiErrorBanner error={activityError} />

          <SmoothReveal
            isLoading={activityLoading}
            skeleton={
              <div className="space-y-2">
                {[1, 2, 3, 4].map((row) => (
                  <div key={row} className="space-y-2 bg-muted p-3.5">
                    <Skeleton className="h-4 w-40" />
                    <Skeleton className="h-3 w-56" />
                  </div>
                ))}
              </div>
            }
          >
            {activity.length === 0 ? (
              <Alert variant="info">
                <AlertTitle>No activity recorded yet</AlertTitle>
                <AlertDescription>
                  Sign-ins, password resets, profile edits, and status updates
                  for this account will appear here automatically.
                </AlertDescription>
              </Alert>
            ) : (
              <div className="space-y-1.5">
                {activity.map((item) => {
                  const reasonText =
                    typeof item.metadata?.reason === "string"
                      ? item.metadata.reason
                      : null;

                  return (
                    <div
                      key={item.id}
                      className="space-y-1.5 bg-muted p-3.5 text-xs"
                    >
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <Badge variant={actionBadgeVariant(item.action)}>
                          {formatActionLabel(item.action)}
                        </Badge>
                        <span className="tabular-nums text-[11px] text-muted-foreground">
                          {formatDate(item.created_at)}
                        </span>
                      </div>
                      <p className="text-muted-foreground">
                        Actor:{" "}
                        <span className="font-medium text-foreground">
                          {item.actor_email ?? "System / Unauthenticated"}
                        </span>
                        {item.ip_address ? ` · IP ${item.ip_address}` : ""}
                      </p>
                      {reasonText ? (
                        <p className="bg-background px-2.5 py-1.5 text-foreground">
                          Note: {reasonText}
                        </p>
                      ) : null}
                    </div>
                  );
                })}
              </div>
            )}
          </SmoothReveal>
        </div>
      )}
    </div>
  );
}

export interface CustomerDetailSheetProps {
  userId: string | null;
  currentAdminId: string | undefined;
  onClose: () => void;
  onUserMutated: (user: UserRecord) => void;
}

export function CustomerDetailSheet({
  userId,
  currentAdminId,
  onClose,
  onUserMutated,
}: CustomerDetailSheetProps) {
  const [record, setRecord] = React.useState<UserRecord | null>(null);
  const [loading, setLoading] = React.useState(false);
  const [loadError, setLoadError] = React.useState<unknown>(null);

  React.useEffect(() => {
    if (!userId) return;
    const controller = new AbortController();

    usersApi
      .get(userId, controller.signal)
      .then((res) => {
        setRecord(res.data);
        setLoadError(null);
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setLoadError(err);
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });

    return () => controller.abort();
  }, [userId]);

  const isCurrentRecord = Boolean(userId && record && record.id === userId);
  const showSkeleton = Boolean(
    userId && ((!isCurrentRecord && !loadError) || loading),
  );

  return (
    <Sheet
      open={Boolean(userId)}
      onOpenChange={(open) => {
        if (!open) {
          setLoadError(null);
          onClose();
        }
      }}
      side="right"
      title={isCurrentRecord && record ? record.full_name : "Account Details"}
      description={
        isCurrentRecord && record
          ? record.email
          : "Inspect account access, manage status & sessions, or view audit activity."
      }
      className="sm:max-w-lg"
    >
      <SmoothReveal
        isLoading={showSkeleton}
        skeleton={
          <div className="space-y-4">
            <div className="space-y-3 bg-muted p-4">
              <Skeleton className="h-5 w-32" />
              <div className="grid grid-cols-2 gap-3">
                <Skeleton className="h-8 w-full" />
                <Skeleton className="h-8 w-full" />
              </div>
            </div>
            <Skeleton className="h-10 w-full" />
            <Skeleton className="h-10 w-full" />
            <Skeleton className="h-10 w-full" />
          </div>
        }
      >
        {loadError ? (
          <ApiErrorBanner error={loadError} />
        ) : isCurrentRecord && record ? (
          <DetailEditor
            key={`${record.id}-${record.updated_at}`}
            record={record}
            currentAdminId={currentAdminId}
            onUpdated={(updated) => {
              setRecord(updated);
              onUserMutated(updated);
            }}
          />
        ) : null}
      </SmoothReveal>
    </Sheet>
  );
}
