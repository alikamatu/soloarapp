import Link from "next/link";

import { buttonVariants } from "@/components/ui/button-variants";

export default function NotFoundPage() {
  return (
    <main className="mx-auto flex min-h-screen max-w-md flex-col justify-center px-4 py-12">
      <div className="space-y-4">
        <p className="font-mono text-xs uppercase tracking-wider text-muted-foreground">
          Error 404
        </p>
        <h1 className="text-2xl font-semibold tracking-[-0.025em]">
          Page Not Found
        </h1>
        <p className="text-sm leading-relaxed text-muted-foreground">
          The route you requested does not exist in this application.
        </p>
        <div className="pt-2">
          <Link href="/" className={buttonVariants()}>
            Return Home
          </Link>
        </div>
      </div>
    </main>
  );
}
