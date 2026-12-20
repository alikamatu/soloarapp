"use client";

import { useCallback, useState } from "react";
import type { z } from "zod";

import { applySanitizer, type InputSanitizerKind } from "@/lib/sanitize";
import { validateWithSchema, type ValidationState } from "@/lib/validation";

export interface UseValidatedFieldOptions<T = string> {
  initialValue?: string;
  schema: z.ZodType<T>;
  sanitizer?: InputSanitizerKind;
  maxLength?: number;
  validateOnChange?: boolean;
}

export interface UseValidatedFieldReturn<T = string> {
  value: string;
  touched: boolean;
  error: string | undefined;
  state: ValidationState;
  setValue: (next: string) => void;
  onChange: (next: string) => void;
  onBlur: () => void;
  validate: () => { valid: boolean; value?: T; error?: string };
  reset: (next?: string) => void;
  setExternalError: (message: string | undefined) => void;
}

/**
 * Manages live sanitization, blur/change validation, and Apple-style visual state for any text input.
 */
export function useValidatedField<T = string>({
  initialValue = "",
  schema,
  sanitizer = "text",
  maxLength,
  validateOnChange = false,
}: UseValidatedFieldOptions<T>): UseValidatedFieldReturn<T> {
  const [value, setRawValue] = useState(initialValue);
  const [touched, setTouched] = useState(false);
  const [error, setError] = useState<string | undefined>(undefined);
  const [state, setState] = useState<ValidationState>("idle");

  const runValidation = useCallback(
    (candidate: string) => {
      const result = validateWithSchema(schema, candidate);
      setError(result.error);
      setState(result.state);
      return result;
    },
    [schema],
  );

  const onChange = useCallback(
    (next: string) => {
      const cleaned = applySanitizer(next, sanitizer, maxLength);
      setRawValue(cleaned);
      if (touched || validateOnChange) {
        runValidation(cleaned);
      } else if (error) {
        setError(undefined);
        setState("idle");
      }
    },
    [sanitizer, maxLength, touched, validateOnChange, runValidation, error],
  );

  const onBlur = useCallback(() => {
    setTouched(true);
    runValidation(value);
  }, [runValidation, value]);

  const validate = useCallback(() => {
    setTouched(true);
    return runValidation(value);
  }, [runValidation, value]);

  const reset = useCallback(
    (next = initialValue) => {
      setRawValue(next);
      setTouched(false);
      setError(undefined);
      setState("idle");
    },
    [initialValue],
  );

  const setExternalError = useCallback((message: string | undefined) => {
    setError(message);
    setState(message ? "invalid" : "idle");
  }, []);

  return {
    value,
    touched,
    error,
    state,
    setValue: onChange,
    onChange,
    onBlur,
    validate,
    reset,
    setExternalError,
  };
}
