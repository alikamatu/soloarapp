"use client";

import * as React from "react";
import { Download, FileSpreadsheet, Save } from "lucide-react";

import {
  formatBatchDate,
  formatDateToYmd,
  parseYmdToDate,
} from "@/components/admin/auctions/auction-ui-helpers";
import { FormField } from "@/components/forms/form-field";
import { SmoothReveal } from "@/components/motion/motion-primitives";
import { Button } from "@/components/ui/button";
import { DatePicker } from "@/components/ui/date-picker";
import { EmptyState } from "@/components/ui/empty-state";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { biddersApi } from "@/lib/bidders";
import { resultsApi } from "@/lib/results";
import { formatCurrency } from "@/lib/utils";
import type { AwardInvoice, SaleDetails } from "@/types/domain";

interface SaleRowProps {
  auctionId: string;
  sale: SaleDetails;
  onSaved: () => void;
}

function SaleRow({ auctionId, sale, onSaved }: SaleRowProps) {
  const { toast } = useToast();
  const [saleCode, setSaleCode] = React.useState(sale.sale_code);
  const [lotNumber, setLotNumber] = React.useState(sale.lot_number ?? "");
  const [awardDate, setAwardDate] = React.useState(sale.award_date);
  const [isSaving, setIsSaving] = React.useState(false);

  const isDirty =
    saleCode.trim() !== sale.sale_code ||
    lotNumber.trim() !== (sale.lot_number ?? "") ||
    awardDate !== sale.award_date;
  const id = `sale-details-${sale.import_id}`;

  async function handleSubmit(event: React.FormEvent) {
    event.preventDefault();
    setIsSaving(true);
    try {
      await biddersApi.updateSale(auctionId, sale.import_id, {
        sale_code: saleCode.trim() || null,
        lot_number: lotNumber.trim() || null,
        award_date: awardDate,
      });
      toast({ variant: "success", title: "Sale details saved" });
      onSaved();
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Could not save the sale details",
        description: getErrorMessage(err),
      });
    } finally {
      setIsSaving(false);
    }
  }

  return (
    <form
      onSubmit={handleSubmit}
      className="grid items-end grid-cols-1 gap-3 bg-muted p-4 sm:grid-cols-2 lg:grid-cols-[1fr_1fr_1fr_auto]"
    >
      <FormField id={`${id}-code`} label="Sale Code">
        <Input
          id={`${id}-code`}
          value={saleCode}
          sanitizer="text"
          maxLength={60}
          onValueChange={setSaleCode}
        />
      </FormField>
      <FormField id={`${id}-lot`} label="Verizon Lot Number">
        <Input
          id={`${id}-lot`}
          value={lotNumber}
          sanitizer="text"
          maxLength={60}
          placeholder="Read from the award file"
          onValueChange={setLotNumber}
        />
      </FormField>
      <FormField id={`${id}-date`} label="Invoice Date">
        <DatePicker
          id={`${id}-date`}
          value={parseYmdToDate(awardDate)}
          clearable
          placeholder="Day in the sale code"
          onValueChange={(date) => setAwardDate(formatDateToYmd(date) ?? null)}
        />
      </FormField>
      <Button
        type="submit"
        variant={isDirty ? "default" : "secondary"}
        disabled={!isDirty}
        isLoading={isSaving}
        leftIcon={<Save className="h-3.5 w-3.5" />}
      >
        Save
      </Button>
    </form>
  );
}

export interface AwardInvoicesPanelProps {
  auctionId: string;
  reloadTick: number;
}

/** Sale details and the Award Invoice each winner receives. */
export function AwardInvoicesPanel({
  auctionId,
  reloadTick,
}: AwardInvoicesPanelProps) {
  const { toast } = useToast();
  const [data, setData] = React.useState<{
    auctionId: string;
    sales: SaleDetails[];
    invoices: AwardInvoice[];
  } | null>(null);
  const [localTick, setLocalTick] = React.useState(0);
  const [isDownloading, setIsDownloading] = React.useState(false);

  React.useEffect(() => {
    const controller = new AbortController();
    Promise.all([
      biddersApi.listSales(auctionId, controller.signal),
      resultsApi.listInvoices(auctionId, controller.signal),
    ])
      .then(([sales, invoices]) =>
        setData({ auctionId, sales: sales.data, invoices: invoices.data }),
      )
      .catch((err) => {
        if (controller.signal.aborted) return;
        setData({ auctionId, sales: [], invoices: [] });
        toast({
          variant: "destructive",
          title: "Could not load invoices",
          description: getErrorMessage(err),
        });
      });
    return () => controller.abort();
  }, [auctionId, reloadTick, localTick, toast]);

  const current = data?.auctionId === auctionId ? data : null;
  const invoices = current?.invoices ?? [];

  async function download(list: AwardInvoice[]) {
    setIsDownloading(true);
    try {
      for (const invoice of list) {
        await resultsApi.downloadInvoice(invoice);
      }
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Download failed",
        description: getErrorMessage(err),
      });
    } finally {
      setIsDownloading(false);
    }
  }

  return (
    <section className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-base font-semibold tracking-[-0.015em] text-foreground">
            Award Invoices ({invoices.length})
          </h2>
          <p className="text-xs text-muted-foreground">
            One file per winner per sale, at the price they bid. Set the lot
            number and date before sending.
          </p>
        </div>
        {invoices.length > 1 ? (
          <Button
            type="button"
            size="sm"
            isLoading={isDownloading}
            leftIcon={<Download className="h-4 w-4" />}
            onClick={() => void download(invoices)}
          >
            Download All
          </Button>
        ) : null}
      </div>

      <SmoothReveal
        isLoading={current === null}
        skeleton={
          <div className="space-y-2">
            <Skeleton className="h-20 w-full" />
            <Skeleton className="h-20 w-full" />
          </div>
        }
      >
        <div className="space-y-4">
          <div className="space-y-2">
            {(current?.sales ?? []).map((sale) => (
              <SaleRow
                key={JSON.stringify(sale)}
                auctionId={auctionId}
                sale={sale}
                onSaved={() => setLocalTick((t) => t + 1)}
              />
            ))}
          </div>

          {invoices.length === 0 ? (
            <EmptyState
              icon={<FileSpreadsheet className="h-5 w-5" />}
              title="No invoices yet"
              description="They appear here once Verizon's award file is matched."
            />
          ) : (
            <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
              {invoices.map((invoice) => (
                <div
                  key={`${invoice.import_id}:${invoice.customer_id}`}
                  className="flex flex-col justify-between gap-3 bg-muted p-4"
                >
                  <div className="min-w-0">
                    <p className="break-words font-mono text-sm font-bold text-foreground">
                      {invoice.filename}
                    </p>
                    <p className="mt-0.5 text-xs text-muted-foreground">
                      Bill to {invoice.bill_to_name}
                    </p>
                  </div>
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <p className="text-xs tabular-nums text-muted-foreground">
                      <span className="font-mono text-sm font-semibold text-foreground">
                        {formatCurrency(invoice.total_amount)}
                      </span>{" "}
                      · {invoice.line_count} lot
                      {invoice.line_count === 1 ? "" : "s"} ·{" "}
                      {invoice.total_units.toLocaleString()} units ·{" "}
                      {formatBatchDate(invoice.award_date)}
                    </p>
                    <Button
                      type="button"
                      variant="secondary"
                      size="sm"
                      disabled={isDownloading}
                      leftIcon={<Download className="h-3.5 w-3.5" />}
                      onClick={() => void download([invoice])}
                    >
                      Download
                    </Button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </SmoothReveal>
    </section>
  );
}
