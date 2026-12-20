"use client";

import * as React from "react";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { CheckCircle2, KeyRound, Mail, RefreshCw } from "lucide-react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { buttonVariants } from "@/components/ui/button-variants";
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
import { Tabs } from "@/components/ui/tabs";
import { useToast } from "@/components/ui/toast";
import { useValidatedField } from "@/hooks/use-field-validation";
import { isApiClientError } from "@/lib/api";
import { authApi } from "@/lib/auth";
import { emailSchema, tokenSchema } from "@/lib/validation";

function normalizeSubmittedToken(raw: string): string {
  const trimmed = raw.trim();
  if (trimmed.includes("token=")) {
    try {
      const parsed = new URL(trimmed);
      const fromParam = parsed.searchParams.get("token");
      if (fromParam) return fromParam.trim();
    } catch {
      const match = /[?&]token=([^&#\s]+)/.exec(trimmed);
      if (match?.[1]) return decodeURIComponent(match[1]).trim();
    }
  }
  return trimmed;
}

function looksLikeSha256HexHash(value: string): boolean {
  return /^[0-9a-f]{64}$/i.test(value.trim());
}

function VerifyEmailContent() {
  const searchParams = useSearchParams();
  const { toast } = useToast();

  const urlToken = searchParams.get("token") ?? "";
  const urlEmail = searchParams.get("email") ?? "";

  const tokenField = useValidatedField({
    initialValue: urlToken,
    schema: tokenSchema,
    sanitizer: "text",
  });
  const emailField = useValidatedField({
    initialValue: urlEmail,
    schema: emailSchema,
    sanitizer: "email",
  });

  const [tab, setTab] = React.useState(urlToken ? "verify" : "verify");
  const [verifiedMessage, setVerifiedMessage] = React.useState<string | null>(
    null,
  );
  const [verifyError, setVerifyError] = React.useState<unknown>(null);
  const [isVerifying, setIsVerifying] = React.useState(Boolean(urlToken));

  const [resendMessage, setResendMessage] = React.useState<string | null>(null);
  const [resendError, setResendError] = React.useState<unknown>(null);
  const [isResending, setIsResending] = React.useState(false);

  const autoAttemptedRef = React.useRef(false);

  React.useEffect(() => {
    if (!urlToken || autoAttemptedRef.current) return;
    autoAttemptedRef.current = true;

    authApi
      .verifyEmail({ token: urlToken.trim() })
      .then((res) => {
        setVerifiedMessage(res.data.message);
        setVerifyError(null);
      })
      .catch((err) => {
        setVerifyError(err);
      })
      .finally(() => {
        setIsVerifying(false);
      });
  }, [urlToken]);

  async function handleVerifySubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setVerifyError(null);

    const tokenRes = tokenField.validate();
    if (!tokenRes.valid) return;

    const normalizedToken = normalizeSubmittedToken(tokenRes.value!);
    if (looksLikeSha256HexHash(normalizedToken)) {
      tokenField.setExternalError(
        "This looks like the 64-character SHA-256 token_hash stored in PostgreSQL. Paste the raw 43-character token from the verification email or backend dev log instead.",
      );
      return;
    }

    setIsVerifying(true);
    try {
      const res = await authApi.verifyEmail({ token: normalizedToken });
      setVerifiedMessage(res.data.message);
      toast({
        variant: "success",
        title: "Email verified",
        description: "Your account is active. You can sign in now.",
      });
    } catch (err) {
      if (isApiClientError(err) && err.fields.length > 0) {
        const mapped = err.getFieldErrors();
        if (mapped.token) tokenField.setExternalError(mapped.token);
      }
      setVerifyError(err);
    } finally {
      setIsVerifying(false);
    }
  }

  async function handleResendSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setResendMessage(null);
    setResendError(null);

    const emailRes = emailField.validate();
    if (!emailRes.valid) return;

    setIsResending(true);
    try {
      const res = await authApi.resendVerification({ email: emailRes.value! });
      setResendMessage(res.data.message);
      toast({
        variant: "success",
        title: "Verification link sent",
        description: "Check your inbox for a fresh verification email.",
      });
    } catch (err) {
      if (isApiClientError(err) && err.fields.length > 0) {
        const mapped = err.getFieldErrors();
        if (mapped.email) emailField.setExternalError(mapped.email);
      }
      setResendError(err);
    } finally {
      setIsResending(false);
    }
  }

  if (verifiedMessage) {
    return (
      <Card>
        <CardHeader>
          <div className="mb-2 flex h-11 w-11 items-center justify-center bg-success-soft text-success">
            <CheckCircle2 className="h-5 w-5" />
          </div>
          <CardTitle>Email Verified</CardTitle>
          <CardDescription>{verifiedMessage}</CardDescription>
        </CardHeader>
        <CardFooter className="flex flex-col gap-3">
          <Link href="/login" className={buttonVariants({ className: "w-full" })}>
            Continue to Sign In
          </Link>
        </CardFooter>
      </Card>
    );
  }

  if (isVerifying && urlToken) {
    return <PageSkeleton variant="form" />;
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>Email Verification</CardTitle>
        <CardDescription>
          Confirm your email address using the link or token sent via Resend, or
          request a new verification email.
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <Tabs
          options={[
            { value: "verify", label: "Verify Token" },
            { value: "resend", label: "Resend Email" },
          ]}
          value={tab}
          onValueChange={setTab}
          className="w-full"
        />

        {tab === "verify" ? (
          <form onSubmit={handleVerifySubmit} className="space-y-4" noValidate>
            <ApiErrorBanner error={verifyError} />

            <FormField
              id="verify-token"
              label="Verification token"
              required
              hint="Paste the token from your verification email"
              state={tokenField.state}
              error={tokenField.error}
            >
              <Input
                id="verify-token"
                name="token"
                type="text"
                placeholder="Paste verification token"
                sanitizer="text"
                clearable
                leftAddon={<KeyRound className="h-4 w-4" />}
                validationState={tokenField.state}
                value={tokenField.value}
                onValueChange={tokenField.onChange}
                onBlur={tokenField.onBlur}
              />
            </FormField>

            <Button
              type="submit"
              className="w-full"
              isLoading={isVerifying}
              loadingText="Verifying…"
            >
              Verify email address
            </Button>
          </form>
        ) : (
          <form onSubmit={handleResendSubmit} className="space-y-4" noValidate>
            {resendMessage ? (
              <Alert variant="success">
                <AlertTitle>Request sent</AlertTitle>
                <AlertDescription>{resendMessage}</AlertDescription>
              </Alert>
            ) : null}

            <ApiErrorBanner error={resendError} />

            <FormField
              id="resend-email"
              label="Account email"
              required
              state={emailField.state}
              error={emailField.error}
              successMessage={
                emailField.state === "valid"
                  ? "Valid email address"
                  : undefined
              }
            >
              <Input
                id="resend-email"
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
              leftIcon={<RefreshCw className="h-4 w-4" />}
              isLoading={isResending}
              loadingText="Sending…"
            >
              Send verification email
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

export default function VerifyEmailPage() {
  return (
    <React.Suspense fallback={<PageSkeleton variant="form" />}>
      <VerifyEmailContent />
    </React.Suspense>
  );
}
