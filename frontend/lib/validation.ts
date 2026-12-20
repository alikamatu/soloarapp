import { z } from "zod";

import {
  sanitizeCurrencyInput,
  sanitizeEmail,
  sanitizeReferenceCode,
  sanitizeText,
  sanitizeUsername,
} from "@/lib/sanitize";

export type ValidationState = "idle" | "valid" | "invalid" | "warning";

export interface FieldValidationResult<T = string> {
  valid: boolean;
  state: ValidationState;
  value?: T;
  error?: string;
}

export function validateWithSchema<T>(
  schema: z.ZodType<T>,
  value: unknown,
): FieldValidationResult<T> {
  const parsed = schema.safeParse(value);
  if (parsed.success) {
    return { valid: true, state: "valid", value: parsed.data };
  }
  const firstError =
    parsed.error.issues[0]?.message ?? "Please enter a valid value";
  return { valid: false, state: "invalid", error: firstError };
}

export const emailSchema = z
  .string()
  .transform((value) => sanitizeEmail(value))
  .pipe(
    z
      .string()
      .min(1, "Email address is required")
      .email("Enter a valid email address"),
  );

export const usernameSchema = z
  .string()
  .transform((value) => sanitizeUsername(value))
  .pipe(
    z
      .string()
      .min(3, "Username must be at least 3 characters")
      .max(32, "Username must be at most 32 characters")
      .regex(
        /^[a-z0-9][a-z0-9._-]*$/,
        "Start with a letter or number; use letters, numbers, '.', '_' or '-'",
      ),
  );

export const optionalUsernameSchema = z
  .string()
  .transform((value) => sanitizeUsername(value))
  .refine(
    (value) =>
      value.length === 0 ||
      (value.length >= 3 &&
        value.length <= 32 &&
        /^[a-z0-9][a-z0-9._-]*$/.test(value)),
    "Username must be 3–32 characters (letters, numbers, '.', '_' or '-')",
  );

export const loginIdentifierSchema = z
  .string()
  .transform((value) => sanitizeEmail(value))
  .pipe(
    z
      .string()
      .min(1, "Email or username is required")
      .refine(
        (value) =>
          value.includes("@")
            ? /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(value)
            : value.length >= 3 && /^[a-z0-9][a-z0-9._-]*$/.test(value),
        "Enter a valid email address or username",
      ),
  );

export const fullNameSchema = z
  .string()
  .transform((v) => sanitizeText(v, { trim: true, maxLength: 120 }))
  .pipe(z.string().min(2, "Full name must be at least 2 characters"));

export const optionalFullNameSchema = z
  .string()
  .transform((v) => sanitizeText(v, { trim: true, maxLength: 120 }))
  .refine(
    (v) => v.length === 0 || v.length >= 2,
    "Full name must be at least 2 characters",
  );

export const optionalCompanySchema = z
  .string()
  .transform((v) => sanitizeText(v, { trim: true, maxLength: 120 }))
  .pipe(z.string().max(120, "Company name must be at most 120 characters"));

export const tokenSchema = z
  .string()
  .transform((v) => sanitizeText(v, { trim: true, maxLength: 256 }))
  .pipe(z.string().min(10, "Enter a valid token from your email"));

export const passwordLoginSchema = z
  .string()
  .min(1, "Password is required");

export const strongPasswordSchema = z
  .string()
  .min(12, "Must be at least 12 characters")
  .regex(/[A-Z]/, "Include at least one uppercase letter")
  .regex(/[a-z]/, "Include at least one lowercase letter")
  .regex(/[0-9]/, "Include at least one number")
  .regex(/[^A-Za-z0-9]/, "Include at least one symbol");

export interface PasswordStrength {
  score: 0 | 1 | 2 | 3 | 4;
  label: "Too short" | "Weak" | "Fair" | "Good" | "Strong";
  checks: {
    minLength: boolean;
    uppercase: boolean;
    lowercase: boolean;
    number: boolean;
    symbol: boolean;
  };
}

export function evaluatePasswordStrength(password: string): PasswordStrength {
  const checks = {
    minLength: password.length >= 12,
    uppercase: /[A-Z]/.test(password),
    lowercase: /[a-z]/.test(password),
    number: /[0-9]/.test(password),
    symbol: /[^A-Za-z0-9]/.test(password),
  };

  if (password.length === 0) {
    return { score: 0, label: "Too short", checks };
  }

  const passed = Object.values(checks).filter(Boolean).length;
  if (!checks.minLength) {
    return {
      score: password.length >= 8 ? 1 : 0,
      label: password.length >= 8 ? "Weak" : "Too short",
      checks,
    };
  }
  if (passed <= 2) return { score: 1, label: "Weak", checks };
  if (passed === 3) return { score: 2, label: "Fair", checks };
  if (passed === 4) return { score: 3, label: "Good", checks };
  return { score: 4, label: "Strong", checks };
}

export const loginSchema = z.object({
  email: emailSchema,
  password: passwordLoginSchema,
});

export type LoginInput = z.infer<typeof loginSchema>;

export const forgotPasswordSchema = z.object({
  email: emailSchema,
});

export type ForgotPasswordInput = z.infer<typeof forgotPasswordSchema>;

export const resetPasswordSchema = z
  .object({
    token: z
      .string()
      .transform((value) => sanitizeText(value, { trim: true }))
      .pipe(z.string().min(1, "Reset token is required")),
    newPassword: strongPasswordSchema,
    confirmPassword: z.string().min(1, "Please confirm your new password"),
  })
  .refine((data) => data.newPassword === data.confirmPassword, {
    message: "Passwords do not match",
    path: ["confirmPassword"],
  });

export type ResetPasswordInput = z.infer<typeof resetPasswordSchema>;

export const bidAmountSchema = z
  .string()
  .transform((value) => sanitizeCurrencyInput(value))
  .pipe(
    z
      .string()
      .min(1, "Bid amount is required")
      .regex(/^\d+(\.\d{1,2})?$/, "Use up to 2 decimal places")
      .refine((value) => Number(value) > 0, "Bid amount must be greater than $0.00"),
  );

export const customerAccountSchema = z.object({
  fullName: z
    .string()
    .transform((v) => sanitizeText(v, { trim: true, maxLength: 120 }))
    .pipe(z.string().min(2, "Full name must be at least 2 characters")),
  email: emailSchema,
  companyName: z
    .string()
    .transform((v) => sanitizeText(v, { trim: true, maxLength: 120 }))
    .pipe(z.string().min(2, "Company name is required")),
});

export const auctionTitleSchema = z
  .string()
  .transform((v) => sanitizeText(v, { trim: true, maxLength: 160 }))
  .pipe(
    z
      .string()
      .min(3, "Auction title must be at least 3 characters")
      .max(160, "Auction title must be at most 160 characters"),
  );

export const auctionReferenceCodeSchema = z
  .string()
  .transform((v) => sanitizeReferenceCode(v))
  .refine(
    (v) =>
      v.length === 0 ||
      (v.length >= 2 && v.length <= 64 && /^[A-Z0-9._-]+$/.test(v)),
    "Use 2–64 uppercase letters, numbers, '-', '_', or '.'",
  );

export const auctionDescriptionSchema = z
  .string()
  .transform((v) =>
    sanitizeText(v, { multiline: true, trim: true, maxLength: 2000 }),
  )
  .pipe(z.string().max(2000, "Description must be at most 2,000 characters"));

export const batchNameSchema = z
  .string()
  .transform((v) => sanitizeText(v, { trim: true, maxLength: 120 }))
  .pipe(
    z
      .string()
      .min(2, "Batch name must be at least 2 characters")
      .max(120, "Batch name must be at most 120 characters"),
  );

export const optionalBatchNameSchema = z
  .string()
  .transform((v) => sanitizeText(v, { trim: true, maxLength: 120 }))
  .refine(
    (v) => v.length === 0 || v.length >= 2,
    "Batch name must be at least 2 characters",
  );

export const auctionSchema = z
  .object({
    title: auctionTitleSchema,
    referenceCode: auctionReferenceCodeSchema.optional(),
    opensAt: z.date().nullable().optional(),
    closesAt: z.date().nullable().optional(),
  })
  .refine(
    (data) => !data.opensAt || !data.closesAt || data.closesAt > data.opensAt,
    {
      message: "Closing date must be after the opening date",
      path: ["closesAt"],
    },
  );

export const paginationSchema = z.object({
  page: z.coerce.number().int().min(1).default(1),
  per_page: z.coerce.number().int().min(1).max(100).default(25),
});
