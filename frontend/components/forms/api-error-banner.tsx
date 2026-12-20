import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { getErrorMessage, isApiClientError } from "@/lib/api";

export interface ApiErrorBannerProps {
  error: unknown;
  title?: string;
  className?: string;
}

/**
 * Displays standardized API errors including optional field-level issues and request correlation ID.
 */
export function ApiErrorBanner({
  error,
  title,
  className,
}: ApiErrorBannerProps) {
  if (!error) return null;

  const message = getErrorMessage(error);
  const apiError = isApiClientError(error) ? error : null;

  return (
    <Alert variant="destructive" className={className}>
      {title ? <AlertTitle>{title}</AlertTitle> : null}
      <AlertDescription className="space-y-1.5">
        <p>{message}</p>
        {apiError && apiError.fields.length > 0 ? (
          <ul className="list-disc pl-4">
            {apiError.fields.map((fieldError, idx) => (
              <li key={`${fieldError.field}-${idx}`}>
                <span className="font-medium">{fieldError.field}:</span>{" "}
                {fieldError.message}
              </li>
            ))}
          </ul>
        ) : null}
        {apiError?.requestId ? (
          <p className="font-mono text-[11px] text-muted-foreground">
            Reference ID: {apiError.requestId}
          </p>
        ) : null}
      </AlertDescription>
    </Alert>
  );
}
