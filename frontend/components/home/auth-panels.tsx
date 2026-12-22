"use client";

import * as React from "react";
import { useRouter, useSearchParams } from "next/navigation";
import {
  ArrowLeft,
  AtSign,
  CheckCircle2,
  Clock,
  KeyRound,
  Lock,
  Mail,
  MailCheck,
  RefreshCw,
  ShieldAlert,
  User,
} from "lucide-react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { ValidationSummary } from "@/components/forms/validation-summary";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { PageSkeleton } from "@/components/ui/page-skeleton";
import { PasswordInput } from "@/components/ui/password-input";
import { Tabs } from "@/components/ui/tabs";
import { useToast } from "@/components/ui/toast";
import { useValidatedField } from "@/hooks/use-field-validation";
import { useSession } from "@/hooks/use-session";
import { getErrorMessage, isApiClientError } from "@/lib/api";
import { authApi, getSafePostLoginRoute } from "@/lib/auth";
import {
  emailSchema,
  loginIdentifierSchema,
  passwordLoginSchema,
  strongPasswordSchema,
  tokenSchema,
  usernameSchema,
} from "@/lib/validation";

export type LandingView =
  | "hero"
  | "login"
  | "register"
  | "reset-password"
  | "verify-email";

interface PanelSwitchProps {
  onNavigate: (view: LandingView, emailHint?: string) => void;
  prefillEmail?: string;
}

function PanelHeader({
  backLabel,
  onBack,
  title,
  description,
}: {
  backLabel: string;
  onBack: () => void;
  title: string;
  description: string;
}) {
  return (
    <div className="space-y-3 pb-2">
      <button
        type="button"
        onClick={onBack}
        className="group inline-flex min-h-[36px] items-center gap-2 bg-background pr-3 text-xs font-medium text-muted-foreground transition-colors hover:text-foreground"
      >
        <ArrowLeft className="h-3.5 w-3.5 transition-transform duration-150 group-hover:-translate-x-0.5" />
        <span>{backLabel}</span>
      </button>
      <div className="space-y-1.5">
        <h1 className="font-display text-[2.25rem] leading-[1.02] font-normal tracking-[-0.04em] text-foreground sm:text-[2.75rem]">
          {title}
          <span className="text-primary">.</span>
        </h1>
        <p className="text-sm leading-relaxed text-muted-foreground">
          {description}
        </p>
      </div>
    </div>
  );
}

export function LoginPanel({ onNavigate, prefillEmail }: PanelSwitchProps) {
  const router = useRouter();
  const searchParams = useSearchParams();
  const { toast } = useToast();
  const { user, isLoading: sessionLoading, setUser } = useSession();

  const nextParam = searchParams.get("next");

  const identifierField = useValidatedField({
    initialValue: prefillEmail ?? "",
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

  const emailHint = identifierField.value.includes("@")
    ? identifierField.value
    : undefined;

  return (
    <div className="w-full max-w-md space-y-5">
      <PanelHeader
        backLabel="Overview"
        onBack={() => onNavigate("hero")}
        title="Sign in"
        description="Sign in with your administrator or customer email or username."
      />

      <form onSubmit={handleSubmit} className="space-y-4" noValidate>
        <ApiErrorBanner error={submitError} />

        {needsVerification ? (
          <Alert variant="warning">
            <AlertTitle>Email verification required</AlertTitle>
            <AlertDescription className="space-y-2">
              <p>
                Confirm your email address from the Resend verification link
                before signing in.
              </p>
              <button
                type="button"
                onClick={() => onNavigate("verify-email", emailHint)}
                className="inline-flex items-center gap-1.5 font-medium text-primary underline-offset-4 hover:underline"
              >
                <MailCheck className="h-3.5 w-3.5" />
                Verify or resend verification email
              </button>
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

        <div className="space-y-4 pt-2">
          <Button
            type="submit"
            size="lg"
            className="w-full"
            isLoading={isSubmitting}
            loadingText="Signing in…"
          >
            Sign in
          </Button>

          <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 text-xs text-muted-foreground">
            <button
              type="button"
              onClick={() => onNavigate("reset-password", emailHint)}
              className="font-medium text-primary underline-offset-4 hover:underline"
            >
              Forgot password?
            </button>

            <div className="flex items-center gap-4">
              <button
                type="button"
                onClick={() => onNavigate("register", emailHint)}
                className="font-medium text-foreground underline-offset-4 hover:text-primary hover:underline"
              >
                Create account
              </button>
              <button
                type="button"
                onClick={() => onNavigate("verify-email", emailHint)}
                className="font-medium text-foreground underline-offset-4 hover:text-primary hover:underline"
              >
                Verify email
              </button>
            </div>
          </div>
        </div>
      </form>
    </div>
  );
}

export function RegisterPanel({ onNavigate, prefillEmail }: PanelSwitchProps) {
  const router = useRouter();
  const { toast } = useToast();
  const { user, isLoading: sessionLoading } = useSession();

  const emailField = useValidatedField({
    initialValue: prefillEmail ?? "",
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
      router.replace(getSafePostLoginRoute(null, user.role));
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
      <div className="w-full max-w-md space-y-5">
        <div className="flex h-11 w-11 items-center justify-center bg-success-soft text-success">
          <CheckCircle2 className="h-5 w-5" />
        </div>
        <div className="space-y-1.5">
          <h1 className="font-display text-[2.25rem] leading-[1.02] font-normal tracking-[-0.04em] text-foreground sm:text-[2.75rem]">
            Verify email<span className="text-primary">.</span>
          </h1>
          <p className="text-sm leading-relaxed text-muted-foreground">
            We sent a verification link via Resend to{" "}
            <span className="font-medium text-foreground">
              {registeredEmail}
            </span>
            .
          </p>
        </div>

        <Alert variant="info">
          <AlertTitle>One last step</AlertTitle>
          <AlertDescription>{registeredMessage}</AlertDescription>
        </Alert>

        <div className="flex flex-col gap-2.5 pt-1">
          <Button
            type="button"
            size="lg"
            className="w-full"
            onClick={() => onNavigate("verify-email", registeredEmail)}
          >
            Enter verification token
          </Button>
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
          <button
            type="button"
            onClick={() => onNavigate("login", registeredEmail)}
            className="pt-1 text-center text-xs font-medium text-primary underline-offset-4 hover:underline"
          >
            Back to sign in
          </button>
        </div>
      </div>
    );
  }

  return (
    <>
      <div className="w-full max-w-lg space-y-4">
        <PanelHeader
          backLabel="Sign in"
          onBack={() => onNavigate("login")}
          title="Create account"
          description="Register with your email and username. Email verification is required before bidding."
        />

        <form onSubmit={handleSubmit} className="space-y-3.5" noValidate>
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

          <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-2">
            <FormField
              id="reg-email"
              label="Email address"
              required
              state={emailField.state}
              error={emailField.error}
              successMessage={
                emailField.state === "valid" ? "Valid email" : undefined
              }
            >
              <Input
                id="reg-email"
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
              id="reg-username"
              label="Username"
              required
              state={usernameField.state}
              error={usernameField.error}
              successMessage={
                usernameField.state === "valid" ? "Valid username" : undefined
              }
            >
              <Input
                id="reg-username"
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
          </div>

          <FormField
            id="reg-password"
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
              id="reg-password"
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
            id="reg-confirm-password"
            label="Confirm password"
            required
            state={confirmState}
            error={confirmError}
            successMessage={
              confirmState === "valid" ? "Passwords match" : undefined
            }
          >
            <PasswordInput
              id="reg-confirm-password"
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

          <div className="space-y-2.5 bg-muted p-3.5">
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
                      className="font-medium text-primary underline-offset-4 hover:underline"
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
                      className="font-medium text-primary underline-offset-4 hover:underline"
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

          <div className="space-y-3 pt-1">
            <Button
              type="submit"
              size="lg"
              className="w-full"
              isLoading={isSubmitting}
              loadingText="Creating account…"
            >
              Create account
            </Button>
            <p className="text-center text-xs text-muted-foreground">
              Already have an account?{" "}
              <button
                type="button"
                onClick={() => onNavigate("login")}
                className="font-medium text-primary underline-offset-4 hover:underline"
              >
                Sign in
              </button>
            </p>
          </div>
        </form>
      </div>

      <Dialog
        open={legalDialog === "terms"}
        onOpenChange={(open) => !open && setLegalDialog(null)}
        title="Terms of Service"
        description="WessBids account and wholesale bidding terms."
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

function formatExpiry(iso: string): string {
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "soon";
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(parsed);
}

export function ResetPasswordPanel({
  onNavigate,
  prefillEmail,
}: PanelSwitchProps) {
  const searchParams = useSearchParams();
  const { toast } = useToast();

  const initialToken = searchParams.get("token") ?? "";
  const [tab, setTab] = React.useState(initialToken ? "complete" : "request");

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

  const emailField = useValidatedField({
    initialValue: prefillEmail ?? "",
    schema: emailSchema,
    sanitizer: "email",
  });
  const [requestMessage, setRequestMessage] = React.useState<string | null>(
    null,
  );
  const [requestError, setRequestError] = React.useState<unknown>(null);
  const [isRequesting, setIsRequesting] = React.useState(false);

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
      onNavigate("login");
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
    <div className="w-full max-w-md space-y-4">
      <PanelHeader
        backLabel="Sign in"
        onBack={() => onNavigate("login")}
        title="Reset password"
        description="Request a single-use reset link via Resend, or enter your reset token."
      />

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
        <form onSubmit={handleRequestSubmit} className="space-y-4" noValidate>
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
            size="lg"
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
        <form onSubmit={handleCompleteSubmit} className="space-y-3.5" noValidate>
          {tokenCheckState === "valid" && tokenExpiresAt ? (
            <Alert variant="info">
              <AlertTitle className="flex items-center gap-2">
                <Clock className="h-4 w-4" />
                Verified reset link
              </AlertTitle>
              <AlertDescription>
                Single-use token confirmed. Valid until{" "}
                <span className="font-medium text-foreground">
                  {formatExpiry(tokenExpiresAt)}
                </span>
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
            size="lg"
            className="w-full"
            isLoading={isCompleting}
            loadingText="Updating password…"
          >
            Update password
          </Button>
        </form>
      )}
    </div>
  );
}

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

export function VerifyEmailPanel({
  onNavigate,
  prefillEmail,
}: PanelSwitchProps) {
  const searchParams = useSearchParams();
  const { toast } = useToast();

  const urlToken = searchParams.get("token") ?? "";
  const urlEmail = searchParams.get("email") ?? prefillEmail ?? "";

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

  const [tab, setTab] = React.useState("verify");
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
      <div className="w-full max-w-md space-y-5">
        <div className="flex h-11 w-11 items-center justify-center bg-success-soft text-success">
          <CheckCircle2 className="h-5 w-5" />
        </div>
        <div className="space-y-1.5">
          <h1 className="font-display text-[2.25rem] leading-[1.02] font-normal tracking-[-0.04em] text-foreground sm:text-[2.75rem]">
            Email verified<span className="text-primary">.</span>
          </h1>
          <p className="text-sm leading-relaxed text-muted-foreground">
            {verifiedMessage}
          </p>
        </div>
        <Button
          type="button"
          size="lg"
          className="w-full"
          onClick={() => onNavigate("login", emailField.value || undefined)}
        >
          Continue to sign in
        </Button>
      </div>
    );
  }

  if (isVerifying && urlToken) {
    return <PageSkeleton variant="form" />;
  }

  return (
    <div className="w-full max-w-md space-y-4">
      <PanelHeader
        backLabel="Sign in"
        onBack={() => onNavigate("login")}
        title="Verify email"
        description="Confirm your email address using the link or token sent via Resend."
      />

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
            size="lg"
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
              emailField.state === "valid" ? "Valid email address" : undefined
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
            size="lg"
            className="w-full"
            leftIcon={<RefreshCw className="h-4 w-4" />}
            isLoading={isResending}
            loadingText="Sending…"
          >
            Send verification email
          </Button>
        </form>
      )}
    </div>
  );
}
