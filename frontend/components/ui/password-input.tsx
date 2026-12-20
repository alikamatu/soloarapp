"use client";

import * as React from "react";
import { Check, Eye, EyeOff } from "lucide-react";

import { Input, type InputProps } from "@/components/ui/input";
import { cn } from "@/lib/utils";
import { evaluatePasswordStrength } from "@/lib/validation";

export interface PasswordInputProps extends Omit<InputProps, "type"> {
  showStrength?: boolean;
}

const STRENGTH_BAR_COLORS = [
  "bg-secondary",
  "bg-destructive",
  "bg-warning",
  "bg-info",
  "bg-success",
] as const;

export const PasswordInput = React.forwardRef<
  HTMLInputElement,
  PasswordInputProps
>(({ showStrength = false, value = "", rightAddon, ...props }, ref) => {
  const [visible, setVisible] = React.useState(false);
  const stringValue = typeof value === "string" ? value : "";
  const strength = React.useMemo(
    () => (showStrength ? evaluatePasswordStrength(stringValue) : null),
    [showStrength, stringValue],
  );

  return (
    <div className="space-y-2">
      <Input
        ref={ref}
        type={visible ? "text" : "password"}
        value={value}
        rightAddon={
          <div className="flex items-center gap-1">
            {rightAddon}
            <button
              type="button"
              aria-label={visible ? "Hide password" : "Show password"}
              onClick={() => setVisible((prev) => !prev)}
              className="flex h-7 w-7 items-center justify-center rounded-none bg-secondary text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
            >
              {visible ? (
                <EyeOff className="h-4 w-4" />
              ) : (
                <Eye className="h-4 w-4" />
              )}
            </button>
          </div>
        }
        {...props}
      />

      {strength && stringValue.length > 0 ? (
        <div className="space-y-2 bg-muted p-3">
          <div className="flex items-center justify-between text-xs">
            <span className="text-muted-foreground">Password strength</span>
            <span
              className={cn(
                "font-medium",
                strength.score <= 1 && "text-destructive",
                strength.score === 2 && "text-warning",
                strength.score === 3 && "text-info",
                strength.score === 4 && "text-success",
              )}
            >
              {strength.label}
            </span>
          </div>

          <div className="grid grid-cols-4 gap-1" aria-hidden="true">
            {[1, 2, 3, 4].map((segment) => (
              <div
                key={segment}
                className={cn(
                  "h-1 rounded-none transition-colors duration-200",
                  strength.score >= segment
                    ? STRENGTH_BAR_COLORS[strength.score]
                    : "bg-secondary",
                )}
              />
            ))}
          </div>

          <ul className="grid grid-cols-2 gap-x-3 gap-y-1 text-[11px] text-muted-foreground">
            <StrengthCheckItem met={strength.checks.minLength} label="12+ characters" />
            <StrengthCheckItem met={strength.checks.uppercase} label="Uppercase (A-Z)" />
            <StrengthCheckItem met={strength.checks.lowercase} label="Lowercase (a-z)" />
            <StrengthCheckItem met={strength.checks.number} label="Number (0-9)" />
            <StrengthCheckItem met={strength.checks.symbol} label="Symbol (!@#$)" />
          </ul>
        </div>
      ) : null}
    </div>
  );
});
PasswordInput.displayName = "PasswordInput";

function StrengthCheckItem({ met, label }: { met: boolean; label: string }) {
  return (
    <li className={cn("flex items-center gap-1.5", met && "text-success")}>
      <Check
        className={cn(
          "h-3 w-3 shrink-0",
          met ? "text-success" : "text-muted-foreground",
        )}
      />
      <span>{label}</span>
    </li>
  );
}
