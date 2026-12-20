"use client";

import * as React from "react";
import { AtSign, Check, Copy, KeyRound, Lock, Mail } from "lucide-react";

import { ApiErrorBanner } from "@/components/forms/api-error-banner";
import { FormField } from "@/components/forms/form-field";
import { ValidationSummary } from "@/components/forms/validation-summary";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { PasswordInput } from "@/components/ui/password-input";
import { Select } from "@/components/ui/select";
import { useToast } from "@/components/ui/toast";
import { useValidatedField } from "@/hooks/use-field-validation";
import { isApiClientError } from "@/lib/api";
import { usersApi } from "@/lib/users";
import {
  emailSchema,
  strongPasswordSchema,
  usernameSchema,
} from "@/lib/validation";
import type { UserRecord, UserRole, UserStatus } from "@/types/domain";

const ROLE_OPTIONS = [
  {
    value: "customer",
    label: "Customer",
    description: "Browse published auctions and submit private bids",
  },
  {
    value: "admin",
    label: "Administrator",
    description: "Full platform management, customer accounts, and audit access",
  },
];

const STATUS_OPTIONS = [
  {
    value: "active",
    label: "Active",
    description: "Verified immediately; can sign in right away",
  },
  {
    value: "pending",
    label: "Pending verification",
    description: "Requires email verification before first sign in",
  },
];

function generateStrongPassword(length = 16): string {
  const upper = "ABCDEFGHJKLMNPQRSTUVWXYZ";
  const lower = "abcdefghijkmnopqrstuvwxyz";
  const digits = "23456789";
  const symbols = "!@#$%^&*-_+=?";
  const all = upper + lower + digits + symbols;

  const randomValues = new Uint32Array(length);
  crypto.getRandomValues(randomValues);

  const chars: string[] = [
    upper[randomValues[0] % upper.length],
    lower[randomValues[1] % lower.length],
    digits[randomValues[2] % digits.length],
    symbols[randomValues[3] % symbols.length],
  ];

  for (let i = 4; i < length; i += 1) {
    chars.push(all[randomValues[i] % all.length]);
  }

  const shuffleValues = new Uint32Array(chars.length);
  crypto.getRandomValues(shuffleValues);
  for (let i = chars.length - 1; i > 0; i -= 1) {
    const j = shuffleValues[i] % (i + 1);
    const tmp = chars[i];
    chars[i] = chars[j];
    chars[j] = tmp;
  }

  return chars.join("");
}

export interface CustomerCreateDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onCreated: (user: UserRecord) => void;
}

export function CustomerCreateDialog({
  open,
  onOpenChange,
  onCreated,
}: CustomerCreateDialogProps) {
  const { toast } = useToast();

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

  const [role, setRole] = React.useState<UserRole>("customer");
  const [status, setStatus] = React.useState<UserStatus>("active");
  const [mustChangePassword, setMustChangePassword] = React.useState(false);
  const [sendVerificationEmail, setSendVerificationEmail] =
    React.useState(true);
  const [copiedPassword, setCopiedPassword] = React.useState(false);
  const [submitError, setSubmitError] = React.useState<unknown>(null);
  const [isSubmitting, setIsSubmitting] = React.useState(false);

  const confirmError = React.useMemo(() => {
    if (confirmExternalError) return confirmExternalError;
    if (!confirmTouched && confirmPassword.length === 0) return undefined;
    if (confirmPassword.length === 0) return "Please confirm the password";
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

  function resetForm() {
    emailField.reset("");
    usernameField.reset("");
    passwordField.reset("");
    setConfirmPassword("");
    setConfirmTouched(false);
    setConfirmExternalError(undefined);
    setRole("customer");
    setStatus("active");
    setMustChangePassword(false);
    setSendVerificationEmail(true);
    setCopiedPassword(false);
    setSubmitError(null);
  }

  function handleOpenChange(nextOpen: boolean) {
    if (!nextOpen) {
      resetForm();
    }
    onOpenChange(nextOpen);
  }

  function handleGeneratePassword() {
    const generated = generateStrongPassword(16);
    passwordField.onChange(generated);
    setConfirmPassword(generated);
    setConfirmExternalError(undefined);
    setCopiedPassword(false);
  }

  async function handleCopyPassword() {
    if (!passwordField.value) return;
    try {
      await navigator.clipboard.writeText(passwordField.value);
      setCopiedPassword(true);
      toast({
        variant: "info",
        title: "Password copied",
        description: "Share it securely with the account holder.",
      });
    } catch {
      toast({
        variant: "warning",
        title: "Clipboard unavailable",
        description: "Reveal and copy the password manually.",
      });
    }
  }

  async function handleSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSubmitError(null);
    setConfirmExternalError(undefined);
    setConfirmTouched(true);

    const emailRes = emailField.validate();
    const usernameRes = usernameField.validate();
    const passwordRes = passwordField.validate();

    let confirmValid = true;
    if (confirmPassword.length === 0) {
      setConfirmExternalError("Please confirm the password");
      confirmValid = false;
    } else if (confirmPassword !== passwordField.value) {
      setConfirmExternalError("Passwords do not match");
      confirmValid = false;
    }

    if (
      !emailRes.valid ||
      !usernameRes.valid ||
      !passwordRes.valid ||
      !confirmValid
    ) {
      return;
    }

    setIsSubmitting(true);
    try {
      const response = await usersApi.create({
        email: emailRes.value!,
        username: usernameRes.value!,
        password: passwordRes.value!,
        confirm_password: confirmPassword,
        role,
        status,
        must_change_password: mustChangePassword,
        send_verification_email:
          status === "pending" ? sendVerificationEmail : false,
      });

      toast({
        variant: "success",
        title: `${role === "admin" ? "Administrator" : "Customer"} account created`,
        description: `@${response.data.username ?? response.data.full_name} (${response.data.email}) is ready.`,
      });
      onCreated(response.data);
      handleOpenChange(false);
    } catch (err) {
      if (isApiClientError(err) && err.fields.length > 0) {
        const mapped = err.getFieldErrors();
        if (mapped.email) emailField.setExternalError(mapped.email);
        if (mapped.username) usernameField.setExternalError(mapped.username);
        if (mapped.password) passwordField.setExternalError(mapped.password);
        if (mapped.confirm_password) {
          setConfirmExternalError(mapped.confirm_password);
        }
      }
      setSubmitError(err);
    } finally {
      setIsSubmitting(false);
    }
  }

  return (
    <Dialog
      open={open}
      onOpenChange={handleOpenChange}
      title="Create Account"
      description="Create a customer (default) or administrator account with email, username, and a strong password."
      className="sm:max-w-xl"
      footer={
        <>
          <Button
            type="button"
            variant="secondary"
            onClick={() => handleOpenChange(false)}
          >
            Cancel
          </Button>
          <Button
            type="submit"
            form="create-user-form"
            isLoading={isSubmitting}
            loadingText="Creating…"
          >
            Create account
          </Button>
        </>
      }
    >
      <form
        id="create-user-form"
        onSubmit={handleSubmit}
        className="space-y-4"
        noValidate
      >
        <ApiErrorBanner error={submitError} />
        <ValidationSummary
          errors={{
            email: emailField.error,
            username: usernameField.error,
            password: passwordField.error,
            confirm_password: confirmError,
          }}
        />

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <FormField
            id="create-email"
            label="Email address"
            required
            state={emailField.state}
            error={emailField.error}
          >
            <Input
              id="create-email"
              name="email"
              type="email"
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
            id="create-username"
            label="Username"
            required
            hint="3–32 chars (letters, numbers, '.', '_' or '-')"
            state={usernameField.state}
            error={usernameField.error}
          >
            <Input
              id="create-username"
              name="username"
              type="text"
              placeholder="alex.morgan"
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

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <FormField id="create-role" label="Account role" required>
            <Select
              id="create-role"
              ariaLabel="Account role"
              options={ROLE_OPTIONS}
              value={role}
              onValueChange={(next) => {
                if (next === "admin" || next === "customer") setRole(next);
              }}
            />
          </FormField>

          <FormField id="create-status" label="Initial status" required>
            <Select
              id="create-status"
              ariaLabel="Initial status"
              options={STATUS_OPTIONS}
              value={status}
              onValueChange={(next) => {
                if (next === "active" || next === "pending") setStatus(next);
              }}
            />
          </FormField>
        </div>

        {status === "pending" ? (
          <div className="bg-muted p-3">
            <Checkbox
              id="send-verification-email"
              checked={sendVerificationEmail}
              onCheckedChange={setSendVerificationEmail}
              label="Send email verification link via Resend"
              description="The user will verify their email address before signing in."
            />
          </div>
        ) : null}

        <FormField
          id="create-password"
          label="Password"
          required
          state={passwordField.state}
          error={passwordField.error}
        >
          <div className="space-y-2">
            <PasswordInput
              id="create-password"
              name="password"
              autoComplete="new-password"
              placeholder="Minimum 12 characters with mixed case, number & symbol"
              showStrength
              leftAddon={<Lock className="h-4 w-4" />}
              validationState={passwordField.state}
              value={passwordField.value}
              onValueChange={(next) => {
                setCopiedPassword(false);
                setConfirmExternalError(undefined);
                passwordField.onChange(next);
              }}
              onBlur={passwordField.onBlur}
            />
            <div className="flex flex-wrap items-center gap-2">
              <Button
                type="button"
                variant="secondary"
                size="sm"
                leftIcon={<KeyRound className="h-3.5 w-3.5" />}
                onClick={handleGeneratePassword}
              >
                Generate strong password
              </Button>
              {passwordField.value ? (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  leftIcon={
                    copiedPassword ? (
                      <Check className="h-3.5 w-3.5 text-success" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" />
                    )
                  }
                  onClick={handleCopyPassword}
                >
                  {copiedPassword ? "Copied" : "Copy password"}
                </Button>
              ) : null}
            </div>
          </div>
        </FormField>

        <FormField
          id="create-confirm-password"
          label="Confirm password"
          required
          state={confirmState}
          error={confirmError}
          successMessage={
            confirmState === "valid" ? "Passwords match" : undefined
          }
        >
          <PasswordInput
            id="create-confirm-password"
            name="confirm_password"
            autoComplete="new-password"
            placeholder="Re-enter the password"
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

        <div className="bg-muted p-3">
          <Checkbox
            id="create-must-change-password"
            checked={mustChangePassword}
            onCheckedChange={setMustChangePassword}
            label="Require password change at next sign-in"
            description="Optional — prompts the user to choose a private password immediately after signing in."
          />
        </div>
      </form>
    </Dialog>
  );
}
