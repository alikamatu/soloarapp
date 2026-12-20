import { PageSkeleton } from "@/components/ui/page-skeleton";

export default function RootLoading() {
  return (
    <main className="mx-auto min-h-screen max-w-5xl px-4 py-12 md:px-8">
      <PageSkeleton variant="hero" />
    </main>
  );
}
