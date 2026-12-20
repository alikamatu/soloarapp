import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";

export interface ValidationSummaryProps {
  errors: Record<string, string | undefined>;
  title?: string;
}

/**
 * Accessible form-level validation summary allowing keyboard/mobile users to jump to invalid inputs.
 */
export function ValidationSummary({
  errors,
  title = "Please review the highlighted fields",
}: ValidationSummaryProps) {
  const entries = Object.entries(errors).filter(
    (entry): entry is [string, string] => Boolean(entry[1]),
  );

  if (entries.length === 0) return null;

  return (
    <Alert variant="destructive">
      <AlertTitle>{title}</AlertTitle>
      <AlertDescription>
        <ul className="mt-1 space-y-1">
          {entries.map(([field, message]) => (
            <li key={field}>
              <a
                href={`#${field}`}
                className="underline decoration-destructive underline-offset-2 hover:text-destructive"
              >
                {message}
              </a>
            </li>
          ))}
        </ul>
      </AlertDescription>
    </Alert>
  );
}
