"use client";

import * as React from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { AtSign, CheckCircle2, Lock, Mail, RefreshCw } from "lucide-react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { ValidationSummary } from "@/components/forms/validation-summary";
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
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { PageSkeleton } from "@/components/ui/page-skeleton";
import { PasswordInput } from "@/components/ui/password-input";
import { useToast } from "@/components/ui/toast";
import { useValidatedField } from "@/hooks/use-field-validation";
import { useSession } from "@/hooks/use-session";
import { getErrorMessage, isApiClientError } from "@/lib/api";
import { authApi, getDefaultHomeRoute } from "@/lib/auth";
import {
  emailSchema,
  strongPasswordSchema,
  usernameSchema,
} from "@/lib/validation";

export default function RegisterPage() {
  const router = useRouter();
  const { toast } = useToast();
  const { user, isLoading: sessionLoading } = useSession();

  const emailField = useValidatedField({
    schema: emailSchema,
    sanitizer: "email",
  });
  const usernameField = useValidatedField({
    schema: usernameSchema,
    sanitizer: "username",
  });
  const passwordField = useValidatedField({
    schema: strongPasswordSchema,
    sanitizer: "none",
  });

  const [confirmPassword, setConfirmPassword] = React.useState("");
  const [confirmTouched, setConfirmTouched] = React.useState(false);
  const [confirmExternalError, setConfirmExternalError] = React.useState<
    string | undefined
  >(undefined);

  const [acceptTerms, setAcceptTerms] = React.useState(false);
  const [acceptPrivacy, setAcceptPrivacy] = React.useState(false);
  const [termsError, setTermsError] = React.useState<string | undefined>(
    undefined,
  );
  const [privacyError, setPrivacyError] = React.useState<string | undefined>(
    undefined,
  );

  const [legalDialog, setLegalDialog] = React.useState<
    "terms" | "privacy" | null
  >(null);

  const [submitError, setSubmitError] = React.useState<unknown>(null);
  const [isSubmitting, setIsSubmitting] = React.useState(false);
  const [registeredEmail, setRegisteredEmail] = React.useState<string | null>(
    null,
  );
  const [registeredMessage, setRegisteredMessage] = React.useState<string>("");
  const [resending, setResending] = React.useState(false);

  React.useEffect(() => {
    if (!sessionLoading && user) {
      router.replace(getDefaultHomeRoute(user.role));
    }
  }, [sessionLoading, user, router]);

  const confirmError = React.useMemo(() => {
    if (confirmExternalError) return confirmExternalError;
    if (!confirmTouched && confirmPassword.length === 0) return undefined;
    if (confirmPassword.length === 0) return "Please confirm your password";
    if (confirmPassword !== passwordField.value) {
      return "Passwords do not match";
    }
    return undefined;
  }, [
    confirmExternalError,
    confirmTouched,
    confirmPassword,
    passwordField.value,
  ]);

  const confirmState = React.useMemo(() => {
    if (confirmError) return "invalid" as const;
    if (
      confirmPassword.length > 0 &&
      confirmPassword === passwordField.value &&
      passwordField.state === "valid"
    ) {
      return "valid" as const;
    }
    return "idle" as const;
  }, [confirmError, confirmPassword, passwordField.value, passwordField.state]);

  async function handleSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSubmitError(null);
    setConfirmExternalError(undefined);
    setTermsError(undefined);
    setPrivacyError(undefined);
    setConfirmTouched(true);

    const emailRes = emailField.validate();
    const usernameRes = usernameField.validate();
    const passwordRes = passwordField.validate();

    let confirmValid = true;
    if (confirmPassword.length === 0) {
      setConfirmExternalError("Please confirm your password");
      confirmValid = false;
    } else if (confirmPassword !== passwordField.value) {
      setConfirmExternalError("Passwords do not match");
      confirmValid = false;
    }

    let policyValid = true;
    if (!acceptTerms) {
      setTermsError("You must accept the Terms of Service");
      policyValid = false;
    }
    if (!acceptPrivacy) {
      setPrivacyError("You must accept the Privacy Policy");
      policyValid = false;
    }

    if (
      !emailRes.valid ||
      !usernameRes.valid ||
      !passwordRes.valid ||
      !confirmValid ||
      !policyValid
    ) {
      return;
    }

    setIsSubmitting(true);
    try {
      const response = await authApi.register({
        email: emailRes.value!,
        username: usernameRes.value!,
        password: passwordRes.value!,
        confirm_password: confirmPassword,
        accept_terms: acceptTerms,
        accept_privacy_policy: acceptPrivacy,
      });

      setRegisteredEmail(response.data.user.email);
      setRegisteredMessage(response.data.message);
      toast({
        variant: "success",
        title: "Account created",
        description: "Check your email inbox to verify your account.",
      });
    } catch (err) {
      if (isApiClientError(err) && err.fields.length > 0) {
        const mapped = err.getFieldErrors();
        if (mapped.email) emailField.setExternalError(mapped.email);
        if (mapped.username) usernameField.setExternalError(mapped.username);
        if (mapped.password) passwordField.setExternalError(mapped.password);
        if (mapped.confirm_password) {
          setConfirmExternalError(mapped.confirm_password);
        }
        if (mapped.accept_terms) setTermsError(mapped.accept_terms);
        if (mapped.accept_privacy_policy) {
          setPrivacyError(mapped.accept_privacy_policy);
        }
      }
      setSubmitError(err);
    } finally {
      setIsSubmitting(false);
    }
  }

  async function handleResendVerification() {
    if (!registeredEmail) return;
    setResending(true);
    try {
      const res = await authApi.resendVerification({ email: registeredEmail });
      toast({
        variant: "success",
        title: "Verification email sent",
        description: res.data.message,
      });
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Unable to resend",
        description: getErrorMessage(err),
      });
    } finally {
      setResending(false);
    }
  }

  if (sessionLoading || user) {
    return <PageSkeleton variant="form" />;
  }

  if (registeredEmail) {
    return (
      <Card>
        <CardHeader>
          <div className="mb-2 flex h-11 w-11 items-center justify-center bg-success-soft text-success">
            <CheckCircle2 className="h-5 w-5" />
          </div>
          <CardTitle>Verify your email</CardTitle>
          <CardDescription>
            We sent a verification link via Resend to{" "}
            <strong className="font-medium text-foreground">
              {registeredEmail}
            </strong>
            .
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <Alert variant="info">
            <AlertTitle>One last step</AlertTitle>
            <AlertDescription>{registeredMessage}</AlertDescription>
          </Alert>
        </CardContent>
        <CardFooter className="flex flex-col gap-2.5">
          <Link
            href={`/verify-email?email=${encodeURIComponent(registeredEmail)}`}
            className={buttonVariants({ className: "w-full" })}
          >
            Enter verification token
          </Link>
          <Button
            type="button"
            variant="secondary"
            className="w-full"
            leftIcon={<RefreshCw className="h-4 w-4" />}
            isLoading={resending}
            loadingText="Sending…"
            onClick={handleResendVerification}
          >
            Resend verification email
          </Button>
          <Link
            href="/login"
            className="pt-1 text-xs font-medium text-primary underline-offset-4 hover:underline"
          >
            Back to Sign In
          </Link>
        </CardFooter>
      </Card>
    );
  }

  return (
    <>
      <Card>
        <CardHeader>
          <CardTitle>Create Customer Account</CardTitle>
          <CardDescription>
            Register with your email and username. Email verification is
            required before signing in.
          </CardDescription>
        </CardHeader>
        <form onSubmit={handleSubmit} noValidate>
          <CardContent className="space-y-4">
            <ApiErrorBanner error={submitError} />
            <ValidationSummary
              errors={{
                email: emailField.error,
                username: usernameField.error,
                password: passwordField.error,
                confirm_password: confirmError,
                accept_terms: termsError,
                accept_privacy_policy: privacyError,
              }}
            />

            <FormField
              id="email"
              label="Email address"
              required
              state={emailField.state}
              error={emailField.error}
              successMessage={
                emailField.state === "valid" ? "Valid email address" : undefined
              }
            >
              <Input
                id="email"
                name="email"
                type="email"
                autoComplete="email"
                placeholder="buyer@company.com"
                sanitizer="email"
                clearable
                leftAddon={<Mail className="h-4 w-4" />}
                validationState={emailField.state}
                value={emailField.value}
                onValueChange={emailField.onChange}
                onBlur={emailField.onBlur}
              />
            </FormField>

            <FormField
              id="username"
              label="Username"
              required
              hint="3–32 characters: lowercase letters, numbers, '.', '_' or '-'"
              state={usernameField.state}
              error={usernameField.error}
              successMessage={
                usernameField.state === "valid" ? "Valid username" : undefined
              }
            >
              <Input
                id="username"
                name="username"
                type="text"
                autoComplete="username"
                placeholder="jane.buyer"
                sanitizer="username"
                clearable
                leftAddon={<AtSign className="h-4 w-4" />}
                validationState={usernameField.state}
                value={usernameField.value}
                onValueChange={usernameField.onChange}
                onBlur={usernameField.onBlur}
              />
            </FormField>

            <FormField
              id="password"
              label="Password"
              required
              state={passwordField.state}
              error={passwordField.error}
              successMessage={
                passwordField.state === "valid"
                  ? "Strong password meets all requirements"
                  : undefined
              }
            >
              <PasswordInput
                id="password"
                name="password"
                autoComplete="new-password"
                placeholder="Create a strong password"
                showStrength
                leftAddon={<Lock className="h-4 w-4" />}
                validationState={passwordField.state}
                value={passwordField.value}
                onValueChange={(next) => {
                  setConfirmExternalError(undefined);
                  passwordField.onChange(next);
                }}
                onBlur={passwordField.onBlur}
              />
            </FormField>

            <FormField
              id="confirm_password"
              label="Confirm password"
              required
              state={confirmState}
              error={confirmError}
              successMessage={
                confirmState === "valid" ? "Passwords match" : undefined
              }
            >
              <PasswordInput
                id="confirm_password"
                name="confirm_password"
                autoComplete="new-password"
                placeholder="Re-enter your password"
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

            <div className="space-y-3 bg-muted p-4">
              <div className="space-y-1">
                <Checkbox
                  id="accept_terms"
                  checked={acceptTerms}
                  invalid={Boolean(termsError)}
                  onCheckedChange={(checked) => {
                    setAcceptTerms(checked);
                    if (checked) setTermsError(undefined);
                  }}
                  label={
                    <span>
                      I agree to the{" "}
                      <button
                        type="button"
                        onClick={(e) => {
                          e.preventDefault();
                          e.stopPropagation();
                          setLegalDialog("terms");
                        }}
                        className="font-semibold text-primary underline-offset-4 hover:underline"
                      >
                        Terms of Service
                      </button>
                    </span>
                  }
                />
                {termsError ? (
                  <p className="pl-8 text-xs font-medium text-destructive">
                    {termsError}
                  </p>
                ) : null}
              </div>

              <div className="space-y-1">
                <Checkbox
                  id="accept_privacy_policy"
                  checked={acceptPrivacy}
                  invalid={Boolean(privacyError)}
                  onCheckedChange={(checked) => {
                    setAcceptPrivacy(checked);
                    if (checked) setPrivacyError(undefined);
                  }}
                  label={
                    <span>
                      I accept the{" "}
                      <button
                        type="button"
                        onClick={(e) => {
                          e.preventDefault();
                          e.stopPropagation();
                          setLegalDialog("privacy");
                        }}
                        className="font-semibold text-primary underline-offset-4 hover:underline"
                      >
                        Privacy Policy
                      </button>
                    </span>
                  }
                />
                {privacyError ? (
                  <p className="pl-8 text-xs font-medium text-destructive">
                    {privacyError}
                  </p>
                ) : null}
              </div>
            </div>
          </CardContent>

          <CardFooter className="flex flex-col gap-3">
            <Button
              type="submit"
              className="w-full"
              isLoading={isSubmitting}
              loadingText="Creating account…"
            >
              Create account
            </Button>
            <p className="text-xs text-muted-foreground">
              Already have an account?{" "}
              <Link
                href="/login"
                className="font-medium text-primary underline-offset-4 hover:underline"
              >
                Sign in
              </Link>
            </p>
          </CardFooter>
        </form>
      </Card>

      <Dialog
        open={legalDialog === "terms"}
        onOpenChange={(open) => !open && setLegalDialog(null)}
        title="Terms of Service"
        description="Verizon Auction Management Platform account and bidding terms."
        footer={
          <>
            <Button
              type="button"
              variant="secondary"
              onClick={() => setLegalDialog(null)}
            >
              Close
            </Button>
            <Button
              type="button"
              onClick={() => {
                setAcceptTerms(true);
                setTermsError(undefined);
                setLegalDialog(null);
              }}
            >
              Accept Terms
            </Button>
          </>
        }
      >
        <div className="space-y-3 text-sm leading-relaxed text-muted-foreground">
          <p>
            Customer accounts grant authorized access to published auction
            inventory, individual and bulk bid submissions, and personal bid
            history.
          </p>
          <p>
            You are responsible for maintaining the confidentiality of your
            account credentials and for all bids submitted under your account.
            Administrators may suspend accounts or revoke active sessions in
            response to unauthorized activity or policy violations.
          </p>
          <p>
            Statistical price references are informational only and are computed
            deterministically from historical records; you remain solely
            responsible for confirming bid amounts prior to submission.
          </p>
        </div>
      </Dialog>

      <Dialog
        open={legalDialog === "privacy"}
        onOpenChange={(open) => !open && setLegalDialog(null)}
        title="Privacy Policy"
        description="How account, session, and bidding data are protected."
        footer={
          <>
            <Button
              type="button"
              variant="secondary"
              onClick={() => setLegalDialog(null)}
            >
              Close
            </Button>
            <Button
              type="button"
              onClick={() => {
                setAcceptPrivacy(true);
                setPrivacyError(undefined);
                setLegalDialog(null);
              }}
            >
              Accept Policy
            </Button>
          </>
        }
      >
        <div className="space-y-3 text-sm leading-relaxed text-muted-foreground">
          <p>
            We store only the account details, session metadata, and immutable
            audit logs required to operate the auction platform securely and
            maintain transaction integrity.
          </p>
          <p>
            Passwords are hashed using Argon2id and are never stored or logged
            in plain text. Private customer bids are isolated on the backend and
            are never exposed to other customers.
          </p>
          <p>
            Transactional email delivery for account verification and password
            resets is processed through Resend using single-use, time-limited
            cryptographic tokens.
          </p>
        </div>
      </Dialog>
    </>
  );
}
