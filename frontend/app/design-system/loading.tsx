import { PageSkeleton } from "@/components/ui/page-skeleton";

export default function DesignSystemLoading() {
  return (
    <main className="mx-auto max-w-6xl px-4 py-10 md:px-8">
      <PageSkeleton variant="table" />
    </main>
  );
}
