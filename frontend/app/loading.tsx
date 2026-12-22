import { Skeleton } from "@/components/ui/skeleton";

export default function RootLoading() {
  return (
    <div className="flex min-h-dvh w-full flex-col justify-between overflow-hidden bg-background lg:h-dvh">
      <header className="mx-auto flex h-16 w-full max-w-7xl items-center justify-between px-5 sm:h-20 sm:px-8 lg:px-12">
        <Skeleton className="h-8 w-32" />
        <Skeleton className="h-9 w-9 sm:w-48" />
      </header>
      <main className="mx-auto grid w-full max-w-7xl flex-1 grid-cols-1 items-center gap-6 px-5 pt-4 pb-6 sm:px-8 lg:grid-cols-12 lg:gap-8 lg:px-12 lg:py-0">
        <div className="space-y-5 lg:col-span-6">
          <Skeleton className="h-3.5 w-40" />
          <div className="space-y-3">
            <Skeleton className="h-14 w-72 sm:h-20 sm:w-96" />
            <Skeleton className="h-14 w-60 sm:h-20 sm:w-80" />
          </div>
          <Skeleton className="h-5 w-full max-w-sm" />
          <Skeleton className="h-[52px] w-44" />
        </div>
        <div className="lg:col-span-6">
          <Skeleton className="h-[260px] w-full sm:h-[340px] lg:h-[460px]" />
        </div>
      </main>
    </div>
  );
}
