"use client";

import * as React from "react";
import Link from "next/link";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { buttonVariants } from "@/components/ui/button-variants";

export default function GlobalErrorPage({
  error,
  reset,
}: {
  error: Error & { digest?: string };
  reset: () => void;
}) {
  return (
    <main className="mx-auto flex min-h-screen max-w-md flex-col justify-center px-4 py-12">
      <div className="space-y-5">
        <div className="space-y-1.5">
          <p className="font-mono text-xs uppercase tracking-wider text-destructive">
            Application Error
          </p>
          <h1 className="text-2xl font-semibold tracking-[-0.025em]">
            Something went wrong
          </h1>
          <p className="text-sm leading-relaxed text-muted-foreground">
            An unexpected error interrupted this page. You can retry the action
            or return to the home screen.
          </p>
        </div>

        <Alert variant="destructive">
          <AlertTitle>Error details</AlertTitle>
          <AlertDescription className="space-y-1">
            <p>{error.message || "Unexpected application error"}</p>
            {error.digest ? (
              <p className="font-mono text-[11px]">Digest: {error.digest}</p>
            ) : null}
          </AlertDescription>
        </Alert>

        <div className="flex flex-wrap items-center gap-3">
          <Button onClick={reset}>Try again</Button>
          <Link href="/" className={buttonVariants({ variant: "outline" })}>
            Return Home
          </Link>
        </div>
      </div>
    </main>
  );
}
