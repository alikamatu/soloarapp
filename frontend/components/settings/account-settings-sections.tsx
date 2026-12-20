"use client";

import * as React from "react";
import { useRouter } from "next/navigation";
import {
  Building2,
  KeyRound,
  Laptop,
  Lock,
  LogOut,
  RefreshCw,
  Save,
  ShieldCheck,
  User,
} from "lucide-react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { PasswordInput } from "@/components/ui/password-input";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { useValidatedField } from "@/hooks/use-field-validation";
import { useSession } from "@/hooks/use-session";
import { getErrorMessage, isApiClientError } from "@/lib/api";
import { authApi, getDefaultHomeRoute } from "@/lib/auth";
import {
  fullNameSchema,
  optionalCompanySchema,
  passwordLoginSchema,
  strongPasswordSchema,
} from "@/lib/validation";
import type { SessionUser, UserSessionRecord } from "@/types/domain";

function formatTimestamp(iso: string | null | undefined): string {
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
  const os = ua.includes("Macintosh") || ua.includes("Mac OS")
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

interface AccountSettingsContentProps {
  user: SessionUser;
  onUserUpdated: (user: SessionUser) => void;
  onLogout: () => Promise<void>;
}

function AccountSettingsContent({
  user,
  onUserUpdated,
  onLogout,
}: AccountSettingsContentProps) {
  const router = useRouter();
  const { toast } = useToast();

  const fullNameField = useValidatedField({
    initialValue: user.full_name,
    schema: fullNameSchema,
    sanitizer: "text",
  });
  const companyField = useValidatedField({
    initialValue: user.company_name ?? "",
    schema: optionalCompanySchema,
    sanitizer: "text",
  });

  const [profileError, setProfileError] = React.useState<unknown>(null);
  const [savingProfile, setSavingProfile] = React.useState(false);

  const currentPasswordField = useValidatedField({
    schema: passwordLoginSchema,
    sanitizer: "none",
  });
  const newPasswordField = useValidatedField({
    schema: strongPasswordSchema,
    sanitizer: "none",
  });
  const [confirmPassword, setConfirmPassword] = React.useState("");
  const [confirmTouched, setConfirmTouched] = React.useState(false);
  const [confirmExternalError, setConfirmExternalError] = React.useState<
    string | undefined
  >(undefined);
  const [passwordError, setPasswordError] = React.useState<unknown>(null);
  const [changingPassword, setChangingPassword] = React.useState(false);
  const [signingOut, setSigningOut] = React.useState(false);

  // Active sessions state
  const [sessions, setSessions] = React.useState<UserSessionRecord[]>([]);
  const [sessionsLoading, setSessionsLoading] = React.useState(true);
  const [sessionsError, setSessionsError] = React.useState<unknown>(null);
  const [sessionsTick, setSessionsTick] = React.useState(0);
  const [revokingSessionId, setRevokingSessionId] = React.useState<
    string | null
  >(null);

  React.useEffect(() => {
    const controller = new AbortController();

    authApi
      .listSessions(controller.signal)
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
  }, [sessionsTick]);

  const confirmError = React.useMemo(() => {
    if (confirmExternalError) return confirmExternalError;
    if (!confirmTouched && confirmPassword.length === 0) return undefined;
    if (confirmPassword.length === 0) return "Please confirm your new password";
    if (confirmPassword !== newPasswordField.value) {
      return "Passwords do not match";
    }
    return undefined;
  }, [
    confirmExternalError,
    confirmTouched,
    confirmPassword,
    newPasswordField.value,
  ]);

  const confirmState = React.useMemo(() => {
    if (confirmError) return "invalid" as const;
    if (
      confirmPassword.length > 0 &&
      confirmPassword === newPasswordField.value &&
      newPasswordField.state === "valid"
    ) {
      return "valid" as const;
    }
    return "idle" as const;
  }, [
    confirmError,
    confirmPassword,
    newPasswordField.value,
    newPasswordField.state,
  ]);

  async function handleProfileSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setProfileError(null);

    const nameRes = fullNameField.validate();
    const companyRes = companyField.validate();
    if (!nameRes.valid || !companyRes.valid) return;

    setSavingProfile(true);
    try {
      const response = await authApi.updateProfile({
        full_name: nameRes.value!,
        company_name: companyRes.value || undefined,
      });
      onUserUpdated(response.data);
      toast({
        variant: "success",
        title: "Profile updated",
        description: "Your account details have been saved.",
      });
    } catch (err) {
      if (isApiClientError(err) && err.fields.length > 0) {
        const mapped = err.getFieldErrors();
        if (mapped.full_name) fullNameField.setExternalError(mapped.full_name);
        if (mapped.company_name) {
          companyField.setExternalError(mapped.company_name);
        }
      }
      setProfileError(err);
    } finally {
      setSavingProfile(false);
    }
  }

  async function handlePasswordSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setPasswordError(null);
    setConfirmExternalError(undefined);
    setConfirmTouched(true);

    const currentRes = currentPasswordField.validate();
    const nextRes = newPasswordField.validate();

    let confirmValid = true;
    if (confirmPassword.length === 0) {
      setConfirmExternalError("Please confirm your new password");
      confirmValid = false;
    } else if (confirmPassword !== newPasswordField.value) {
      setConfirmExternalError("Passwords do not match");
      confirmValid = false;
    }

    if (!currentRes.valid || !nextRes.valid || !confirmValid) return;

    const wasForced = user.must_change_password;
    setChangingPassword(true);
    try {
      const response = await authApi.changePassword({
        current_password: currentRes.value!,
        new_password: nextRes.value!,
      });
      currentPasswordField.reset("");
      newPasswordField.reset("");
      setConfirmPassword("");
      setConfirmTouched(false);
      if (wasForced) {
        onUserUpdated({ ...user, must_change_password: false });
      }
      setSessionsTick((n) => n + 1);
      toast({
        variant: "success",
        title: "Password changed",
        description: response.data.message,
      });
      if (wasForced) {
        router.replace(getDefaultHomeRoute(user.role));
      }
    } catch (err) {
      if (isApiClientError(err) && err.fields.length > 0) {
        const mapped = err.getFieldErrors();
        if (mapped.current_password) {
          currentPasswordField.setExternalError(mapped.current_password);
        }
        if (mapped.new_password) {
          newPasswordField.setExternalError(mapped.new_password);
        }
      }
      setPasswordError(err);
    } finally {
      setChangingPassword(false);
    }
  }

  async function handleRevokeDevice(session: UserSessionRecord) {
    setRevokingSessionId(session.id);
    try {
      if (session.is_current) {
        await onLogout();
        toast({
          variant: "success",
          title: "Signed out",
          description: "Your current session has been ended.",
        });
        router.replace("/login");
        return;
      }

      await authApi.revokeSession(session.id);
      setSessions((prev) => prev.filter((item) => item.id !== session.id));
      toast({
        variant: "success",
        title: "Device signed out",
        description: "The selected session has been revoked.",
      });
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Unable to revoke session",
        description: getErrorMessage(err),
      });
    } finally {
      setRevokingSessionId(null);
    }
  }

  async function handleSignOut() {
    setSigningOut(true);
    try {
      await onLogout();
      toast({
        variant: "success",
        title: "Signed out",
        description: "Your active session has been ended.",
      });
      router.replace("/login");
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Sign out failed",
        description: getErrorMessage(err),
      });
    } finally {
      setSigningOut(false);
    }
  }

  return (
    <div className="space-y-6">
      {user.must_change_password ? (
        <Alert variant="warning">
          <AlertTitle className="flex items-center gap-2">
            <KeyRound className="h-4 w-4" />
            Password update required
          </AlertTitle>
          <AlertDescription>
            An administrator requires you to replace your temporary password
            before accessing the rest of the portal. Set a new password below to
            continue.
          </AlertDescription>
        </Alert>
      ) : null}

      <section className="space-y-5 bg-muted p-5 sm:p-6">
        <div className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
          <div className="space-y-1">
            <h2 className="text-base font-semibold tracking-[-0.015em]">
              Account Profile
            </h2>
            <p className="text-sm text-muted-foreground">
              Review your verified identity and update your display name or
              company details.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Badge variant="default">{user.role}</Badge>
            <Badge
              variant={user.status === "active" ? "success" : "warning"}
              dot
            >
              {user.status}
            </Badge>
            {user.email_verified ? (
              <Badge variant="info">Verified email</Badge>
            ) : null}
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 bg-background p-4 text-xs sm:grid-cols-3">
          <div>
            <p className="text-muted-foreground">Email address</p>
            <p className="mt-1 truncate font-medium text-foreground">
              {user.email}
            </p>
          </div>
          <div>
            <p className="text-muted-foreground">Username</p>
            <p className="mt-1 truncate font-medium text-foreground">
              {user.username ? `@${user.username}` : "Not set"}
            </p>
          </div>
          <div>
            <p className="text-muted-foreground">Last sign in</p>
            <p className="mt-1 tabular-nums font-medium text-foreground">
              {formatTimestamp(user.last_login_at)}
            </p>
          </div>
        </div>

        <form onSubmit={handleProfileSubmit} className="space-y-4" noValidate>
          <ApiErrorBanner error={profileError} />

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <FormField
              id="settings-full-name"
              label="Full name"
              required
              state={fullNameField.state}
              error={fullNameField.error}
            >
              <Input
                id="settings-full-name"
                name="full_name"
                type="text"
                autoComplete="name"
                placeholder="Your full name"
                sanitizer="text"
                leftAddon={<User className="h-4 w-4" />}
                validationState={fullNameField.state}
                value={fullNameField.value}
                onValueChange={fullNameField.onChange}
                onBlur={fullNameField.onBlur}
              />
            </FormField>

            <FormField
              id="settings-company"
              label="Company name"
              hint="Optional"
              state={
                companyField.value.length > 0 ? companyField.state : "idle"
              }
              error={companyField.error}
            >
              <Input
                id="settings-company"
                name="company_name"
                type="text"
                autoComplete="organization"
                placeholder="Company or organization"
                sanitizer="text"
                leftAddon={<Building2 className="h-4 w-4" />}
                validationState={
                  companyField.value.length > 0 ? companyField.state : "idle"
                }
                value={companyField.value}
                onValueChange={companyField.onChange}
                onBlur={companyField.onBlur}
              />
            </FormField>
          </div>

          <div className="flex justify-end">
            <Button
              type="submit"
              leftIcon={<Save className="h-4 w-4" />}
              isLoading={savingProfile}
              loadingText="Saving…"
            >
              Save profile
            </Button>
          </div>
        </form>
      </section>

      <section className="space-y-5 bg-muted p-5 sm:p-6">
        <div className="flex items-start justify-between gap-4">
          <div className="space-y-1">
            <h2 className="text-base font-semibold tracking-[-0.015em]">
              Password & Security
            </h2>
            <p className="text-sm text-muted-foreground">
              Passwords are protected with Argon2id. Changing your password
              signs out all other active devices.
            </p>
          </div>
          <div className="hidden h-9 w-9 shrink-0 items-center justify-center bg-secondary text-foreground sm:flex">
            <ShieldCheck className="h-4 w-4" />
          </div>
        </div>

        <form onSubmit={handlePasswordSubmit} className="space-y-4" noValidate>
          <ApiErrorBanner error={passwordError} />

          <FormField
            id="settings-current-password"
            label="Current password"
            required
            state={currentPasswordField.state}
            error={currentPasswordField.error}
          >
            <PasswordInput
              id="settings-current-password"
              name="current_password"
              autoComplete="current-password"
              placeholder="Enter your current password"
              leftAddon={<Lock className="h-4 w-4" />}
              validationState={currentPasswordField.state}
              value={currentPasswordField.value}
              onValueChange={currentPasswordField.onChange}
              onBlur={currentPasswordField.onBlur}
            />
          </FormField>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <FormField
              id="settings-new-password"
              label="New password"
              required
              state={newPasswordField.state}
              error={newPasswordField.error}
            >
              <PasswordInput
                id="settings-new-password"
                name="new_password"
                autoComplete="new-password"
                placeholder="Create a new strong password"
                showStrength
                leftAddon={<Lock className="h-4 w-4" />}
                validationState={newPasswordField.state}
                value={newPasswordField.value}
                onValueChange={(next) => {
                  setConfirmExternalError(undefined);
                  newPasswordField.onChange(next);
                }}
                onBlur={newPasswordField.onBlur}
              />
            </FormField>

            <FormField
              id="settings-confirm-password"
              label="Confirm new password"
              required
              state={confirmState}
              error={confirmError}
              successMessage={
                confirmState === "valid" ? "Passwords match" : undefined
              }
            >
              <PasswordInput
                id="settings-confirm-password"
                name="confirm_password"
                autoComplete="new-password"
                placeholder="Re-enter your new password"
                leftAddon={<Lock className="h-4 w-4" />}
                validationState={confirmState}
                value={confirmPassword}
                onValueChange={(next) => {
                  setConfirmExternalError(undefined);
                  setConfirmPassword(next);
                }}
                onBlur={() => setConfirmTouched(true)}
              />
            </FormField>
          </div>

          <div className="flex flex-col-reverse gap-2.5 sm:flex-row sm:items-center sm:justify-between">
            <Button
              type="button"
              variant="destructive"
              leftIcon={<LogOut className="h-4 w-4" />}
              isLoading={signingOut}
              loadingText="Signing out…"
              onClick={handleSignOut}
            >
              Sign out of this session
            </Button>
            <Button
              type="submit"
              isLoading={changingPassword}
              loadingText="Updating password…"
            >
              Update password
            </Button>
          </div>
        </form>
      </section>

      <section className="space-y-4 bg-muted p-5 sm:p-6">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1">
            <h2 className="text-base font-semibold tracking-[-0.015em]">
              Active Sessions
            </h2>
            <p className="text-sm text-muted-foreground">
              Devices currently signed in to your account. Sign out any session
              you do not recognize.
            </p>
          </div>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            leftIcon={<RefreshCw className="h-3.5 w-3.5" />}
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
              {[1, 2].map((item) => (
                <div
                  key={item}
                  className="flex items-center justify-between bg-background p-4"
                >
                  <div className="space-y-2">
                    <Skeleton className="h-4 w-44" />
                    <Skeleton className="h-3 w-64" />
                  </div>
                  <Skeleton className="h-8 w-24" />
                </div>
              ))}
            </div>
          }
        >
          {sessions.length === 0 ? (
            <p className="bg-background p-4 text-sm text-muted-foreground">
              No active sessions found.
            </p>
          ) : (
            <div className="space-y-1.5">
              {sessions.map((session) => (
                <div
                  key={session.id}
                  className="flex flex-col gap-3 bg-background p-4 sm:flex-row sm:items-center sm:justify-between"
                >
                  <div className="flex min-w-0 items-start gap-3">
                    <div className="flex h-9 w-9 shrink-0 items-center justify-center bg-secondary text-foreground">
                      <Laptop className="h-4 w-4" />
                    </div>
                    <div className="min-w-0 space-y-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <p className="truncate text-sm font-medium text-foreground">
                          {summarizeUserAgent(session.user_agent)}
                        </p>
                        {session.is_current ? (
                          <Badge variant="success" dot>
                            Current session
                          </Badge>
                        ) : null}
                      </div>
                      <p className="text-xs text-muted-foreground tabular-nums">
                        IP: {session.ip_address ?? "Local"} · Signed in{" "}
                        {formatTimestamp(session.created_at)} · Expires{" "}
                        {formatTimestamp(session.expires_at)}
                      </p>
                    </div>
                  </div>
                  <Button
                    type="button"
                    variant={session.is_current ? "destructive" : "secondary"}
                    size="sm"
                    isLoading={revokingSessionId === session.id}
                    loadingText="Revoking…"
                    onClick={() => {
                      void handleRevokeDevice(session);
                    }}
                  >
                    {session.is_current ? "Sign out" : "Revoke"}
                  </Button>
                </div>
              ))}
            </div>
          )}
        </SmoothReveal>
      </section>
    </div>
  );
}

/**
 * Shared borderless, sharp-square account profile, password security & active sessions sections
 * used on both Administrator Settings and Customer Settings pages.
 */
export function AccountSettingsSections() {
  const { user, isLoading, setUser, logout } = useSession();

  return (
    <SmoothReveal
      isLoading={isLoading || !user}
      skeleton={
        <div className="space-y-6">
          <div className="space-y-3 bg-muted p-5">
            <Skeleton className="h-5 w-40" />
            <Skeleton className="h-4 w-72" />
            <div className="grid grid-cols-1 gap-4 pt-2 sm:grid-cols-2">
              <Skeleton className="h-10 w-full" />
              <Skeleton className="h-10 w-full" />
            </div>
          </div>
          <div className="space-y-3 bg-muted p-5">
            <Skeleton className="h-5 w-44" />
            <Skeleton className="h-10 w-full" />
            <Skeleton className="h-10 w-full" />
          </div>
        </div>
      }
    >
      {user ? (
        <AccountSettingsContent
          key={user.id}
          user={user}
          onUserUpdated={setUser}
          onLogout={logout}
        />
      ) : null}
    </SmoothReveal>
  );
}
