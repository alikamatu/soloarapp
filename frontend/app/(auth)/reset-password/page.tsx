"use client";

import * as React from "react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Clock, KeyRound, Lock, Mail, ShieldAlert } from "lucide-react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { PageSkeleton } from "@/components/ui/page-skeleton";
import { PasswordInput } from "@/components/ui/password-input";
import { Tabs } from "@/components/ui/tabs";
import { useToast } from "@/components/ui/toast";
import { useValidatedField } from "@/hooks/use-field-validation";
import { getErrorMessage, isApiClientError } from "@/lib/api";
import { authApi } from "@/lib/auth";
import {
  emailSchema,
  strongPasswordSchema,
  tokenSchema,
} from "@/lib/validation";

function formatExpiry(iso: string): string {
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "soon";
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(parsed);
}

function ResetPasswordContent() {
  const router = useRouter();
  const searchParams = useSearchParams();
  const { toast } = useToast();

  const initialToken = searchParams.get("token") ?? "";
  const [tab, setTab] = React.useState(initialToken ? "complete" : "request");

  // Token pre-validation state when opened via Resend link `?token=...`
  const [tokenCheckState, setTokenCheckState] = React.useState<
    "idle" | "checking" | "valid" | "invalid"
  >(initialToken ? "checking" : "idle");
  const [tokenExpiresAt, setTokenExpiresAt] = React.useState<string | null>(
    null,
  );
  const [tokenInvalidReason, setTokenInvalidReason] = React.useState<
    string | null
  >(null);

  React.useEffect(() => {
    if (!initialToken) return;
    const controller = new AbortController();

    authApi
      .verifyResetToken({ token: initialToken.trim() }, controller.signal)
      .then((res) => {
        setTokenExpiresAt(res.data.expires_at);
        setTokenInvalidReason(null);
        setTokenCheckState("valid");
      })
      .catch((err) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setTokenInvalidReason(getErrorMessage(err));
        setTokenCheckState("invalid");
      });

    return () => controller.abort();
  }, [initialToken]);

  // Stage 1: Request reset email
  const emailField = useValidatedField({
    schema: emailSchema,
    sanitizer: "email",
  });
  const [requestMessage, setRequestMessage] = React.useState<string | null>(
    null,
  );
  const [requestError, setRequestError] = React.useState<unknown>(null);
  const [isRequesting, setIsRequesting] = React.useState(false);

  // Stage 2: Complete reset with token + new password
  const tokenField = useValidatedField({
    initialValue: initialToken,
    schema: tokenSchema,
    sanitizer: "text",
  });
  const newPasswordField = useValidatedField({
    schema: strongPasswordSchema,
    sanitizer: "none",
  });
  const [confirmPassword, setConfirmPassword] = React.useState("");
  const [confirmTouched, setConfirmTouched] = React.useState(false);
  const [confirmErrorOverride, setConfirmErrorOverride] = React.useState<
    string | undefined
  >(undefined);
  const [completeError, setCompleteError] = React.useState<unknown>(null);
  const [isCompleting, setIsCompleting] = React.useState(false);

  const confirmError = React.useMemo(() => {
    if (confirmErrorOverride) return confirmErrorOverride;
    if (!confirmTouched && confirmPassword.length === 0) return undefined;
    if (confirmPassword.length === 0) return "Please confirm your new password";
    if (confirmPassword !== newPasswordField.value) {
      return "Passwords do not match";
    }
    return undefined;
  }, [
    confirmErrorOverride,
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

  async function handleRequestSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setRequestMessage(null);
    setRequestError(null);

    const result = emailField.validate();
    if (!result.valid) return;

    setIsRequesting(true);
    try {
      const res = await authApi.forgotPassword({ email: result.value! });
      setRequestMessage(res.data.message);
    } catch (err) {
      if (isApiClientError(err) && err.fields.length > 0) {
        const mapped = err.getFieldErrors();
        if (mapped.email) emailField.setExternalError(mapped.email);
      }
      setRequestError(err);
    } finally {
      setIsRequesting(false);
    }
  }

  async function handleCompleteSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setCompleteError(null);
    setConfirmErrorOverride(undefined);
    setConfirmTouched(true);

    const tokenRes = tokenField.validate();
    const pwdRes = newPasswordField.validate();
    let confirmValid = true;
    if (confirmPassword.length === 0) {
      setConfirmErrorOverride("Please confirm your new password");
      confirmValid = false;
    } else if (confirmPassword !== newPasswordField.value) {
      setConfirmErrorOverride("Passwords do not match");
      confirmValid = false;
    }

    if (!tokenRes.valid || !pwdRes.valid || !confirmValid) return;

    setIsCompleting(true);
    try {
      const res = await authApi.resetPassword({
        token: tokenRes.value!,
        new_password: pwdRes.value!,
      });
      toast({
        variant: "success",
        title: "Password updated",
        description: res.data.message,
      });
      router.replace("/login");
    } catch (err) {
      if (isApiClientError(err) && err.fields.length > 0) {
        const mapped = err.getFieldErrors();
        if (mapped.token) tokenField.setExternalError(mapped.token);
        if (mapped.new_password) {
          newPasswordField.setExternalError(mapped.new_password);
        }
      }
      setCompleteError(err);
    } finally {
      setIsCompleting(false);
    }
  }

  if (tokenCheckState === "checking") {
    return <PageSkeleton variant="form" />;
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>Reset Password</CardTitle>
        <CardDescription>
          Request a single-use reset link via Resend, or enter your reset token
          to set a new password.
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <Tabs
          options={[
            { value: "request", label: "Request Link" },
            { value: "complete", label: "Set New Password" },
          ]}
          value={tab}
          onValueChange={setTab}
          className="w-full"
        />

        {tab === "request" ? (
          <form
            onSubmit={handleRequestSubmit}
            className="space-y-4"
            noValidate
          >
            {requestMessage ? (
              <Alert variant="success">
                <AlertTitle>Reset request received</AlertTitle>
                <AlertDescription>{requestMessage}</AlertDescription>
              </Alert>
            ) : null}

            <ApiErrorBanner error={requestError} />

            <FormField
              id="reset-email"
              label="Email address"
              required
              state={emailField.state}
              error={emailField.error}
              successMessage={
                emailField.state === "valid" ? "Valid email address" : undefined
              }
            >
              <Input
                id="reset-email"
                name="email"
                type="email"
                autoComplete="email"
                placeholder="name@company.com"
                sanitizer="email"
                clearable
                leftAddon={<Mail className="h-4 w-4" />}
                validationState={emailField.state}
                value={emailField.value}
                onValueChange={emailField.onChange}
                onBlur={emailField.onBlur}
              />
            </FormField>

            <Button
              type="submit"
              className="w-full"
              isLoading={isRequesting}
              loadingText="Sending…"
            >
              Send reset instructions
            </Button>
          </form>
        ) : tokenCheckState === "invalid" &&
          tokenField.value.trim() === initialToken.trim() ? (
          <div className="space-y-4">
            <Alert variant="destructive">
              <AlertTitle className="flex items-center gap-2">
                <ShieldAlert className="h-4 w-4" />
                Reset link invalid or expired
              </AlertTitle>
              <AlertDescription>
                {tokenInvalidReason ??
                  "This password reset link is no longer valid. Request a fresh link to continue."}
              </AlertDescription>
            </Alert>
            <div className="flex flex-col gap-2">
              <Button
                type="button"
                className="w-full"
                onClick={() => setTab("request")}
              >
                Request a fresh reset link
              </Button>
              <Button
                type="button"
                variant="secondary"
                className="w-full"
                onClick={() => {
                  tokenField.reset("");
                  setTokenCheckState("idle");
                }}
              >
                Enter a different token manually
              </Button>
            </div>
          </div>
        ) : (
          <form
            onSubmit={handleCompleteSubmit}
            className="space-y-4"
            noValidate
          >
            {tokenCheckState === "valid" && tokenExpiresAt ? (
              <Alert variant="info">
                <AlertTitle className="flex items-center gap-2">
                  <Clock className="h-4 w-4" />
                  Verified reset link
                </AlertTitle>
                <AlertDescription>
                  Single-use token confirmed. Valid until{" "}
                  <strong className="font-medium text-foreground">
                    {formatExpiry(tokenExpiresAt)}
                  </strong>
                  .
                </AlertDescription>
              </Alert>
            ) : null}

            <ApiErrorBanner error={completeError} />

            <FormField
              id="reset-token"
              label="Reset token"
              required
              state={tokenField.state}
              error={tokenField.error}
            >
              <Input
                id="reset-token"
                name="token"
                type="text"
                placeholder="Paste single-use reset token"
                sanitizer="text"
                clearable
                leftAddon={<KeyRound className="h-4 w-4" />}
                validationState={tokenField.state}
                value={tokenField.value}
                onValueChange={(next) => {
                  if (tokenCheckState !== "idle") setTokenCheckState("idle");
                  tokenField.onChange(next);
                }}
                onBlur={tokenField.onBlur}
              />
            </FormField>

            <FormField
              id="new-password"
              label="New password"
              required
              state={newPasswordField.state}
              error={newPasswordField.error}
              successMessage={
                newPasswordField.state === "valid"
                  ? "Strong password meets all requirements"
                  : undefined
              }
            >
              <PasswordInput
                id="new-password"
                name="new_password"
                autoComplete="new-password"
                placeholder="Create a new strong password"
                showStrength
                leftAddon={<Lock className="h-4 w-4" />}
                validationState={newPasswordField.state}
                value={newPasswordField.value}
                onValueChange={(next) => {
                  setConfirmErrorOverride(undefined);
                  newPasswordField.onChange(next);
                }}
                onBlur={newPasswordField.onBlur}
              />
            </FormField>

            <FormField
              id="confirm-new-password"
              label="Confirm new password"
              required
              state={confirmState}
              error={confirmError}
              successMessage={
                confirmState === "valid" ? "Passwords match" : undefined
              }
            >
              <PasswordInput
                id="confirm-new-password"
                name="confirm_password"
                autoComplete="new-password"
                placeholder="Re-enter your new password"
                leftAddon={<Lock className="h-4 w-4" />}
                validationState={confirmState}
                value={confirmPassword}
                onValueChange={(next) => {
                  setConfirmErrorOverride(undefined);
                  setConfirmPassword(next);
                }}
                onBlur={() => setConfirmTouched(true)}
              />
            </FormField>

            <Button
              type="submit"
              className="w-full"
              isLoading={isCompleting}
              loadingText="Updating password…"
            >
              Update password
            </Button>
          </form>
        )}
      </CardContent>

      <CardFooter className="flex justify-center">
        <Link
          href="/login"
          className="text-xs font-medium text-primary underline-offset-4 hover:underline"
        >
          Back to Sign In
        </Link>
      </CardFooter>
    </Card>
  );
}

export default function ResetPasswordPage() {
  return (
    <React.Suspense fallback={<PageSkeleton variant="form" />}>
      <ResetPasswordContent />
    </React.Suspense>
  );
}
