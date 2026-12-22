"use client";

import * as React from "react";
import Link from "next/link";
import {
  ArrowLeft,
  Bell,
  Copy,
  Download,
  MoreHorizontal,
  Plus,
  RefreshCw,
  Trash2,
} from "lucide-react";

import { RoleGuard } from "@/components/auth/role-guard";
import { WessBidsLogo } from "@/components/brand/wessbids-logo";
import { FormField } from "@/components/forms/form-field";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { DataTableShell } from "@/components/tables/data-table-shell";
import { ThemeToggle } from "@/components/theme/theme-toggle";
import {
  Alert,
  AlertDescription,
  AlertTitle,
  Avatar,
  Badge,
  Button,
  Calendar,
  Checkbox,
  Combobox,
  CurrencyInput,
  DatePicker,
  DateRangePicker,
  Dialog,
  DropdownMenu,
  FileDropzone,
  Input,
  PageSkeleton,
  PasswordInput,
  Progress,
  RadioGroup,
  SearchInput,
  Select,
  Separator,
  Sheet,
  Skeleton,
  Switch,
  Tabs,
  Textarea,
  Tooltip,
  useToast,
  type DateRange,
} from "@/components/ui";
import { useValidatedField } from "@/hooks/use-field-validation";
import {
  bidAmountSchema,
  emailSchema,
  strongPasswordSchema,
} from "@/lib/validation";

const GRADE_OPTIONS = [
  { value: "A+", label: "Grade A+", description: "Like-new cosmetic condition" },
  { value: "A", label: "Grade A", description: "Minimal wear, fully tested" },
  { value: "B", label: "Grade B", description: "Light scuffs, 100% functional" },
  { value: "C", label: "Grade C", description: "Visible wear, tested working" },
];

const CATEGORY_OPTIONS = [
  { value: "smartphones", label: "Smartphones", keywords: ["iphone", "galaxy"] },
  { value: "tablets", label: "Tablets", keywords: ["ipad", "tab"] },
  { value: "wearables", label: "Wearables", keywords: ["watch", "band"] },
  { value: "accessories", label: "Accessories", keywords: ["charger", "case"] },
];

export default function DesignSystemPage() {
  const { toast } = useToast();

  const email = useValidatedField({ schema: emailSchema, sanitizer: "email" });
  const password = useValidatedField({
    schema: strongPasswordSchema,
    sanitizer: "none",
    validateOnChange: true,
  });
  const bid = useValidatedField({
    schema: bidAmountSchema,
    sanitizer: "currency",
    validateOnChange: true,
  });

  const [simulatingLoad, setSimulatingLoad] = React.useState(false);
  const [search, setSearch] = React.useState("");
  const [notes, setNotes] = React.useState("");
  const [grade, setGrade] = React.useState("A");
  const [categories, setCategories] = React.useState<string[]>(["smartphones"]);
  const [closeDate, setCloseDate] = React.useState<Date | undefined>(
    () => new Date(),
  );
  const [range, setRange] = React.useState<DateRange>({});
  const [tab, setTab] = React.useState("overview");
  const [underlineTab, setUnderlineTab] = React.useState("active");
  const [confirmBid, setConfirmBid] = React.useState(true);
  const [selectAll, setSelectAll] = React.useState(false);
  const [accessMode, setAccessMode] = React.useState("all");
  const [emailAlerts, setEmailAlerts] = React.useState(true);
  const [workbook, setWorkbook] = React.useState<File | null>(null);
  const [dialogOpen, setDialogOpen] = React.useState(false);
  const [sheetOpen, setSheetOpen] = React.useState(false);
  const [page, setPage] = React.useState(1);

  const bidNumber = Number(bid.value);
  const showPriceWarning =
    bid.state === "valid" && Number.isFinite(bidNumber) && bidNumber > 650;

  function triggerSkeletonPreview() {
    setSimulatingLoad(true);
    setTimeout(() => setSimulatingLoad(false), 900);
  }

  return (
    <RoleGuard allowedRole="admin">
      <div className="min-h-screen bg-background">
        <header className="sticky top-0 z-30 bg-muted">
          <div className="mx-auto flex h-14 max-w-6xl items-center justify-between gap-3 px-4 sm:px-6 md:px-10">
            <div className="flex items-center gap-2.5">
              <Link
                href="/admin/dashboard"
                className="-ml-2 flex h-9 w-9 items-center justify-center bg-muted text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
                aria-label="Back to Admin Dashboard"
              >
                <ArrowLeft className="h-4 w-4" />
              </Link>
              <WessBidsLogo compact size="sm" />
              <div>
                <h1 className="text-[15px] font-semibold tracking-[-0.02em]">
                  UI Component Library
                </h1>
                <p className="hidden text-[11px] text-muted-foreground sm:block">
                  WessBids · San Francisco · Square 0px · Borderless · Light /
                  Dark / System · Spring motion
                </p>
              </div>
            </div>

          <div className="flex items-center gap-2">
            <ThemeToggle variant="menu" />

            <Button
              size="sm"
              variant="ghost"
              leftIcon={<RefreshCw className="h-3.5 w-3.5" />}
              onClick={triggerSkeletonPreview}
            >
              <span className="hidden sm:inline">Preview Skeleton</span>
              <span className="sm:hidden">Skeleton</span>
            </Button>

            <DropdownMenu
              label="Quick Actions"
              trigger={
                <Button
                  variant="outline"
                  size="sm"
                  rightIcon={<MoreHorizontal className="h-4 w-4" />}
                >
                  Actions
                </Button>
              }
              items={[
                {
                  id: "toast-success",
                  label: "Trigger Success Toast",
                  icon: <Bell className="h-4 w-4" />,
                  shortcut: "⌘T",
                  onSelect: () =>
                    toast({
                      variant: "success",
                      title: "Bid submitted",
                      description:
                        "Your bid was validated and recorded transactionally.",
                    }),
                },
                {
                  id: "copy",
                  label: "Copy Sample Reference",
                  icon: <Copy className="h-4 w-4" />,
                  onSelect: () =>
                    toast({
                      variant: "info",
                      title: "Copied to clipboard",
                      description: "VZ-2026-1220-BATCH-01",
                    }),
                },
                {
                  id: "delete",
                  label: "Archive Draft",
                  icon: <Trash2 className="h-4 w-4" />,
                  destructive: true,
                  dividerBefore: true,
                  onSelect: () =>
                    toast({
                      variant: "destructive",
                      title: "Draft archived",
                      description: "Action recorded in immutable audit log.",
                    }),
                },
              ]}
            />
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-6xl px-4 py-8 sm:px-6 md:px-10">
        <SmoothReveal
          isLoading={simulatingLoad}
          skeleton={<PageSkeleton variant="default" />}
        >
          <div className="space-y-14">
            {/* Section 1: Buttons, Badges & Alerts */}
            <section className="grid gap-10 lg:grid-cols-2">
              <div className="space-y-5">
                <div className="space-y-1">
                  <h2 className="text-lg font-semibold tracking-[-0.02em]">
                    Buttons, Badges &amp; Overlays
                  </h2>
                  <p className="text-sm text-muted-foreground">
                    Sharp 0px geometry, spring press physics, 44px mobile touch
                    targets, and semantic status tags.
                  </p>
                </div>

                <div className="flex flex-wrap gap-2">
                  <Button leftIcon={<Plus className="h-4 w-4" />}>Primary</Button>
                  <Button variant="secondary">Secondary</Button>
                  <Button
                    variant="outline"
                    leftIcon={<Download className="h-4 w-4" />}
                  >
                    Export
                  </Button>
                  <Button variant="ghost">Ghost</Button>
                  <Button variant="success">Approve</Button>
                  <Button variant="destructive">Suspend</Button>
                  <Button isLoading loadingText="Saving…">
                    Save
                  </Button>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <Badge variant="default" dot>
                    Published
                  </Badge>
                  <Badge variant="success" dot>
                    Verified
                  </Badge>
                  <Badge variant="warning" dot>
                    Price Warning
                  </Badge>
                  <Badge variant="destructive" dot>
                    Failed Import
                  </Badge>
                  <Badge variant="info">Ready for Review</Badge>
                  <Badge variant="secondary">Draft</Badge>
                  <Tooltip content="Platform Administrator">
                    <Avatar name="Rebecca Doku" size="sm" />
                  </Tooltip>
                </div>

                <div className="flex flex-wrap gap-2">
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() =>
                      toast({
                        variant: "success",
                        title: "Workbook validated",
                        description: "412 rows parsed with 0 errors.",
                      })
                    }
                  >
                    Success Toast
                  </Button>
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() =>
                      toast({
                        variant: "warning",
                        title: "Statistical price warning",
                        description:
                          "Bid exceeds historical 75th percentile (n = 18).",
                      })
                    }
                  >
                    Warning Toast
                  </Button>
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => setDialogOpen(true)}
                  >
                    Open Modal
                  </Button>
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => setSheetOpen(true)}
                  >
                    Open Side Drawer
                  </Button>
                </div>
              </div>

              <div className="space-y-4">
                <div className="space-y-1">
                  <h2 className="text-lg font-semibold tracking-[-0.02em]">
                    Alerts, Progress &amp; Skeletons
                  </h2>
                  <p className="text-sm text-muted-foreground">
                    Left-accented borderless callouts, spring progress bars, and
                    shimmer loading states.
                  </p>
                </div>

                <div className="space-y-2.5">
                  <Alert variant="info" dismissible>
                    <AlertTitle>Import Ready for Review</AlertTitle>
                    <AlertDescription>
                      Daily Verizon batch parsed cleanly. Review mapped columns
                      before publishing.
                    </AlertDescription>
                  </Alert>
                  <Alert variant="warning">
                    <AlertTitle>Bid Above Historical Range</AlertTitle>
                    <AlertDescription>
                      This bid is significantly above comparable winning prices
                      (based on 18 recorded outcomes). Review before confirming.
                    </AlertDescription>
                  </Alert>
                  <Alert variant="success" dismissible>
                    <AlertTitle>Consolidated Workbook Ready</AlertTitle>
                    <AlertDescription>
                      Export snapshot archived with SHA-256 checksum.
                    </AlertDescription>
                  </Alert>
                </div>

                <Progress
                  value={72}
                  label="Processing Verizon_2026_12_20.xlsx"
                  showPercent
                />
                <div className="grid grid-cols-3 gap-2">
                  <Skeleton className="h-8" />
                  <Skeleton className="h-8" />
                  <Skeleton className="h-8" />
                </div>
              </div>
            </section>

            {/* Section 2: Inputs & Selectors */}
            <section className="grid gap-10 lg:grid-cols-2">
              <div className="space-y-5">
                <div className="space-y-1">
                  <h2 className="text-lg font-semibold tracking-[-0.02em]">
                    Validated &amp; Sanitized Inputs
                  </h2>
                  <p className="text-sm text-muted-foreground">
                    Borderless tonal inputs with crisp bottom focus line, live
                    sanitization, and visual indicators.
                  </p>
                </div>

                <div className="space-y-4">
                  <FormField
                    id="demo-email"
                    label="Email Address"
                    required
                    state={email.state}
                    error={email.error}
                    successMessage={
                      email.state === "valid"
                        ? "Sanitized & valid email"
                        : undefined
                    }
                    hint="Spaces and control characters are stripped automatically."
                  >
                    <Input
                      id="demo-email"
                      type="email"
                      sanitizer="email"
                      clearable
                      placeholder="buyer@partner.com"
                      validationState={email.state}
                      value={email.value}
                      onValueChange={email.onChange}
                      onBlur={email.onBlur}
                    />
                  </FormField>

                  <FormField
                    id="demo-password"
                    label="New Password"
                    required
                    state={password.state}
                    error={password.error}
                  >
                    <PasswordInput
                      id="demo-password"
                      showStrength
                      placeholder="Create a 12+ character password"
                      validationState={password.state}
                      value={password.value}
                      onValueChange={password.onChange}
                      onBlur={password.onBlur}
                    />
                  </FormField>

                  <FormField
                    id="demo-bid"
                    label="Bid Amount (try > 650 for statistical warning)"
                    required
                    state={showPriceWarning ? "warning" : bid.state}
                    error={bid.error}
                    warning={
                      showPriceWarning
                        ? "Above historical IQR ($410 – $585 across 18 winning prices). Review before submitting."
                        : undefined
                    }
                    successMessage={
                      bid.state === "valid" && !showPriceWarning
                        ? "Within historical comparable range"
                        : undefined
                    }
                  >
                    <CurrencyInput
                      id="demo-bid"
                      clearable
                      validationState={showPriceWarning ? "warning" : bid.state}
                      value={bid.value}
                      onValueChange={bid.onChange}
                      onBlur={bid.onBlur}
                    />
                  </FormField>

                  <SearchInput
                    value={search}
                    onValueChange={setSearch}
                    shortcutHint="⌘K"
                  />

                  <FormField
                    id="demo-notes"
                    label="Submission Notes"
                    optional
                    characterCount={{ current: notes.length, max: 200 }}
                    hint="HTML tags and control characters are sanitized live."
                  >
                    <Textarea
                      id="demo-notes"
                      maxLength={200}
                      placeholder="Optional administrative or bid note…"
                      value={notes}
                      onValueChange={setNotes}
                    />
                  </FormField>
                </div>
              </div>

              <div className="space-y-5">
                <div className="space-y-1">
                  <h2 className="text-lg font-semibold tracking-[-0.02em]">
                    Selectors, Calendar &amp; Date Pickers
                  </h2>
                  <p className="text-sm text-muted-foreground">
                    Keyboard-accessible Select, multi-select Combobox, and
                    square Calendar with directional month slide.
                  </p>
                </div>

                <div className="space-y-4">
                  <FormField id="demo-grade" label="Device Grade" required>
                    <Select
                      id="demo-grade"
                      options={GRADE_OPTIONS}
                      value={grade}
                      onValueChange={setGrade}
                      clearable
                      validationState={grade ? "valid" : "idle"}
                    />
                  </FormField>

                  <FormField
                    id="demo-categories"
                    label="Inventory Categories (Multi-Select)"
                  >
                    <Combobox
                      id="demo-categories"
                      multiple
                      options={CATEGORY_OPTIONS}
                      values={categories}
                      onValuesChange={setCategories}
                      placeholder="Filter categories…"
                    />
                  </FormField>

                  <div className="grid gap-4 sm:grid-cols-2">
                    <FormField id="demo-close-date" label="Auction Closing Date">
                      <DatePicker
                        id="demo-close-date"
                        value={closeDate}
                        onValueChange={setCloseDate}
                        validationState={closeDate ? "valid" : "idle"}
                      />
                    </FormField>

                    <FormField id="demo-range" label="Historical Date Range">
                      <DateRangePicker
                        id="demo-range"
                        value={range}
                        onValueChange={setRange}
                      />
                    </FormField>
                  </div>

                  <div className="bg-muted p-3">
                    <Calendar
                      mode="single"
                      selected={closeDate}
                      onSelect={setCloseDate}
                      className="mx-auto max-w-[320px]"
                    />
                  </div>
                </div>
              </div>
            </section>

            {/* Section 3: Controls, Tabs, Upload & Table */}
            <section className="grid gap-10 lg:grid-cols-2">
              <div className="space-y-5">
                <div className="space-y-1">
                  <h2 className="text-lg font-semibold tracking-[-0.02em]">
                    Tabs, Switches, Checkboxes &amp; Radios
                  </h2>
                  <p className="text-sm text-muted-foreground">
                    Square spring controls with zero rounded chrome.
                  </p>
                </div>

                <Tabs
                  value={tab}
                  onValueChange={setTab}
                  options={[
                    { value: "overview", label: "Overview" },
                    { value: "bids", label: "Bids", count: 14 },
                    { value: "history", label: "History" },
                  ]}
                />

                <Tabs
                  variant="underline"
                  value={underlineTab}
                  onValueChange={setUnderlineTab}
                  options={[
                    { value: "active", label: "Published", count: 4 },
                    { value: "review", label: "Ready for Review", count: 2 },
                    { value: "archived", label: "Archived" },
                  ]}
                />

                <RadioGroup
                  name="Auction visibility"
                  variant="cards"
                  value={accessMode}
                  onValueChange={setAccessMode}
                  options={[
                    {
                      value: "all",
                      label: "All Active Customers",
                      description: "Visible to all approved accounts",
                    },
                    {
                      value: "selected",
                      label: "Selected Customers",
                      description: "Restricted via customer access list",
                    },
                  ]}
                />

                <div className="space-y-3 bg-muted p-4">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div>
                      <p className="text-sm font-medium text-foreground">
                        Theme Mode
                      </p>
                      <p className="text-xs text-muted-foreground">
                        Light, Dark, or System default
                      </p>
                    </div>
                    <ThemeToggle variant="segmented" />
                  </div>
                  <Separator />
                  <Switch
                    checked={emailAlerts}
                    onCheckedChange={setEmailAlerts}
                    label="Price warning notifications"
                    description="Highlight bids outside historical IQR thresholds"
                  />
                  <Separator />
                  <Checkbox
                    checked={confirmBid}
                    onCheckedChange={setConfirmBid}
                    label="Require confirmation on price warnings"
                    description="Never silently modify or reject unusual customer bids"
                  />
                  <Checkbox
                    checked={selectAll}
                    indeterminate={!selectAll}
                    onCheckedChange={setSelectAll}
                    label="Indeterminate bulk selection checkbox"
                  />
                </div>
              </div>

              <div className="space-y-6">
                <div className="space-y-1">
                  <h2 className="text-lg font-semibold tracking-[-0.02em]">
                    Excel Dropzone &amp; Full-Bleed Table
                  </h2>
                  <p className="text-sm text-muted-foreground">
                    Edge-to-edge on mobile to maximize horizontal table space.
                  </p>
                </div>

                <FormField
                  id="demo-xlsx"
                  label="Verizon Source Workbook (.xlsx)"
                  hint="Validates extension, MIME type, non-empty size, and sanitizes filename."
                >
                  <FileDropzone
                    id="demo-xlsx"
                    file={workbook}
                    onFileChange={(f) => setWorkbook(f)}
                  />
                </FormField>

                <DataTableShell
                  pagination={{
                    page,
                    per_page: 25,
                    total: 64,
                    total_pages: 3,
                  }}
                  onPageChange={setPage}
                >
                  <table className="w-full bg-background text-left text-sm">
                    <thead className="bg-secondary text-xs text-muted-foreground">
                      <tr>
                        <th className="px-4 py-2.5 font-medium">Item ID</th>
                        <th className="px-4 py-2.5 font-medium">Model</th>
                        <th className="px-4 py-2.5 font-medium">Grade</th>
                        <th className="px-4 py-2.5 text-right font-medium">
                          Ref Price
                        </th>
                      </tr>
                    </thead>
                    <tbody>
                      <tr className="bg-background transition-colors hover:bg-secondary">
                        <td className="px-4 py-3 font-mono text-xs">VZ-1042</td>
                        <td className="px-4 py-3 font-medium">
                          iPhone 16 Pro 256GB
                        </td>
                        <td className="px-4 py-3">
                          <Badge variant="success">A+</Badge>
                        </td>
                        <td className="px-4 py-3 text-right tabular-nums">
                          $612.00
                        </td>
                      </tr>
                      <tr className="bg-muted transition-colors hover:bg-secondary">
                        <td className="px-4 py-3 font-mono text-xs">VZ-1043</td>
                        <td className="px-4 py-3 font-medium">
                          Galaxy S25 128GB
                        </td>
                        <td className="px-4 py-3">
                          <Badge variant="default">A</Badge>
                        </td>
                        <td className="px-4 py-3 text-right tabular-nums">
                          $485.00
                        </td>
                      </tr>
                    </tbody>
                  </table>
                </DataTableShell>
              </div>
            </section>
          </div>
        </SmoothReveal>
      </main>

      <Dialog
        open={dialogOpen}
        onOpenChange={setDialogOpen}
        title="Confirm Auction Publication"
        description="Sharp square modal — docks cleanly to the bottom edge on mobile and centers on desktop."
        footer={
          <>
            <Button variant="outline" onClick={() => setDialogOpen(false)}>
              Cancel
            </Button>
            <Button
              onClick={() => {
                setDialogOpen(false);
                toast({
                  variant: "success",
                  title: "Auction published",
                  description: "Inventory is now visible to authorized buyers.",
                });
              }}
            >
              Publish Auction
            </Button>
          </>
        }
      >
        <p className="text-sm leading-relaxed text-muted-foreground">
          Publishing makes 412 verified items available to authorized customers
          and records an immutable audit event.
        </p>
      </Dialog>

      <Sheet
        open={sheetOpen}
        onOpenChange={setSheetOpen}
        side="right"
        title="Item Inspector"
        description="Slide-over detail drawer with spring physics"
      >
        <div className="space-y-4 text-sm">
          <div className="bg-muted p-4">
            <p className="text-xs text-muted-foreground">Source Row #14</p>
            <p className="mt-1 font-semibold">iPhone 16 Pro 256GB · Grade A+</p>
            <p className="mt-1 text-xs text-muted-foreground">
              Median winning price: $565.00 (IQR $520 – $615, n = 22)
            </p>
          </div>
          <Button className="w-full" onClick={() => setSheetOpen(false)}>
            Done
          </Button>
        </div>
      </Sheet>
      </div>
    </RoleGuard>
  );
}
