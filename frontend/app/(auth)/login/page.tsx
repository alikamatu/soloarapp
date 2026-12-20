"use client";

import * as React from "react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Lock, MailCheck, User } from "lucide-react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { ValidationSummary } from "@/components/forms/validation-summary";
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
import { useToast } from "@/components/ui/toast";
import { useValidatedField } from "@/hooks/use-field-validation";
import { useSession } from "@/hooks/use-session";
import { isApiClientError } from "@/lib/api";
import { authApi, getSafePostLoginRoute } from "@/lib/auth";
import { loginIdentifierSchema, passwordLoginSchema } from "@/lib/validation";

function LoginFormContent() {
  const router = useRouter();
  const searchParams = useSearchParams();
  const { toast } = useToast();
  const { user, isLoading: sessionLoading, setUser } = useSession();

  const nextParam = searchParams.get("next");

  const identifierField = useValidatedField({
    schema: loginIdentifierSchema,
    sanitizer: "email",
  });

  const passwordField = useValidatedField({
    schema: passwordLoginSchema,
    sanitizer: "none",
  });

  const [submitError, setSubmitError] = React.useState<unknown>(null);
  const [needsVerification, setNeedsVerification] = React.useState(false);
  const [isSubmitting, setIsSubmitting] = React.useState(false);

  React.useEffect(() => {
    if (!sessionLoading && user) {
      router.replace(getSafePostLoginRoute(nextParam, user.role));
    }
  }, [sessionLoading, user, nextParam, router]);

  async function handleSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSubmitError(null);
    setNeedsVerification(false);

    const identifierResult = identifierField.validate();
    const passwordResult = passwordField.validate();
    if (!identifierResult.valid || !passwordResult.valid) {
      return;
    }

    setIsSubmitting(true);
    try {
      const response = await authApi.login({
        email: identifierResult.value!,
        password: passwordResult.value!,
      });
      setUser(response.data);
      toast({
        variant: "success",
        title: "Signed in",
        description: `Welcome back, ${response.data.full_name}.`,
      });
      router.replace(getSafePostLoginRoute(nextParam, response.data.role));
    } catch (err) {
      if (isApiClientError(err)) {
        if (err.fields.length > 0) {
          const mapped = err.getFieldErrors();
          if (mapped.email) identifierField.setExternalError(mapped.email);
          if (mapped.password) passwordField.setExternalError(mapped.password);
        }
        if (
          err.isForbidden() &&
          err.message.toLowerCase().includes("verify your email")
        ) {
          setNeedsVerification(true);
        }
      }
      setSubmitError(err);
    } finally {
      setIsSubmitting(false);
    }
  }

  if (sessionLoading || user) {
    return <PageSkeleton variant="form" />;
  }

  const verifyHref = identifierField.value.includes("@")
    ? `/verify-email?email=${encodeURIComponent(identifierField.value)}`
    : "/verify-email";

  return (
    <Card>
      <CardHeader>
        <CardTitle>Sign In</CardTitle>
        <CardDescription>
          Sign in with your administrator or customer email or username.
        </CardDescription>
      </CardHeader>
      <form onSubmit={handleSubmit} noValidate>
        <CardContent className="space-y-4">
          <ApiErrorBanner error={submitError} />

          {needsVerification ? (
            <Alert variant="warning">
              <AlertTitle>Email verification required</AlertTitle>
              <AlertDescription className="space-y-2">
                <p>
                  Confirm your email address from the Resend verification link
                  before signing in.
                </p>
                <Link
                  href={verifyHref}
                  className="inline-flex items-center gap-1.5 font-medium text-primary underline-offset-4 hover:underline"
                >
                  <MailCheck className="h-3.5 w-3.5" />
                  Verify or resend verification email
                </Link>
              </AlertDescription>
            </Alert>
          ) : null}

          <ValidationSummary
            errors={{
              email: identifierField.error,
              password: passwordField.error,
            }}
          />

          <FormField
            id="email"
            label="Email or username"
            required
            state={identifierField.state}
            error={identifierField.error}
            successMessage={
              identifierField.state === "valid"
                ? "Valid email or username"
                : undefined
            }
          >
            <Input
              id="email"
              name="email"
              type="text"
              autoComplete="username"
              placeholder="name@company.com or username"
              sanitizer="email"
              clearable
              leftAddon={<User className="h-4 w-4" />}
              validationState={identifierField.state}
              value={identifierField.value}
              onValueChange={identifierField.onChange}
              onBlur={identifierField.onBlur}
            />
          </FormField>

          <FormField
            id="password"
            label="Password"
            required
            state={passwordField.state}
            error={passwordField.error}
          >
            <PasswordInput
              id="password"
              name="password"
              autoComplete="current-password"
              placeholder="Enter your password"
              leftAddon={<Lock className="h-4 w-4" />}
              validationState={passwordField.state}
              value={passwordField.value}
              onValueChange={passwordField.onChange}
              onBlur={passwordField.onBlur}
            />
          </FormField>
        </CardContent>

        <CardFooter className="flex flex-col gap-3">
          <Button
            type="submit"
            className="w-full"
            isLoading={isSubmitting}
            loadingText="Signing in…"
          >
            Sign in
          </Button>
          <div className="flex w-full flex-col items-center gap-2 pt-1 text-xs">
            <Link
              href="/reset-password"
              className="font-medium text-primary underline-offset-4 hover:underline"
            >
              Forgot or need to reset your password?
            </Link>
            <div className="flex flex-wrap items-center justify-center gap-x-4 gap-y-1 text-muted-foreground">
              <span>
                New customer?{" "}
                <Link
                  href="/register"
                  className="font-medium text-foreground underline-offset-4 hover:text-primary hover:underline"
                >
                  Create account
                </Link>
              </span>
              <Link
                href="/verify-email"
                className="font-medium text-foreground underline-offset-4 hover:text-primary hover:underline"
              >
                Verify email
              </Link>
            </div>
          </div>
        </CardFooter>
      </form>
    </Card>
  );
}

export default function LoginPage() {
  return (
    <React.Suspense fallback={<PageSkeleton variant="form" />}>
      <LoginFormContent />
    </React.Suspense>
  );
}
