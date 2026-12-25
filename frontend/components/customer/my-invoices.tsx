"use client";

import * as React from "react";
import { Download } from "lucide-react";

import { formatBatchDate } from "@/components/admin/auctions/auction-ui-helpers";
import { Button } from "@/components/ui/button";
import { useToast } from "@/components/ui/toast";
import { getErrorMessage } from "@/lib/api";
import { resultsApi } from "@/lib/results";
import { formatCurrency } from "@/lib/utils";
import type { AwardInvoice } from "@/types/domain";

/** Award Invoices for the signed-in customer. Shows nothing until they win a lot. */
export function MyInvoices({ reloadTick }: { reloadTick: number }) {
  const { toast } = useToast();
  const [invoices, setInvoices] = React.useState<AwardInvoice[]>([]);
  const [downloadingId, setDownloadingId] = React.useState<string | null>(null);

  React.useEffect(() => {
    const controller = new AbortController();
    resultsApi
      .listMyInvoices(controller.signal)
      .then((res) => setInvoices(res.data))
      .catch((err) => {
        if (controller.signal.aborted) return;
        toast({
          variant: "destructive",
          title: "Could not load your invoices",
          description: getErrorMessage(err),
        });
      });
    return () => controller.abort();
  }, [reloadTick, toast]);

  async function handleDownload(invoice: AwardInvoice) {
    setDownloadingId(invoice.import_id);
    try {
      await resultsApi.downloadMyInvoice(invoice);
    } catch (err) {
      toast({
        variant: "destructive",
        title: "Download failed",
        description: getErrorMessage(err),
      });
    } finally {
      setDownloadingId(null);
    }
  }

  if (invoices.length === 0) return null;

  return (
    <section className="space-y-3">
      <h2 className="text-base font-semibold tracking-[-0.015em] text-foreground">
        My Award Invoices
      </h2>
      <div className="grid grid-cols-1 gap-2 md:grid-cols-2">
        {invoices.map((invoice) => (
          <div
            key={invoice.import_id}
            className="flex flex-wrap items-center justify-between gap-3 bg-muted p-4"
          >
            <div className="min-w-0">
              <p className="text-sm font-semibold text-foreground">
                {invoice.sale_code}
                {invoice.lot_number ? ` · Lot ${invoice.lot_number}` : ""}
              </p>
              <p className="mt-0.5 text-xs tabular-nums text-muted-foreground">
                {formatBatchDate(invoice.award_date)} · {invoice.line_count} lot
                {invoice.line_count === 1 ? "" : "s"} ·{" "}
                {formatCurrency(invoice.total_amount)}
              </p>
            </div>
            <Button
              type="button"
              variant="secondary"
              isLoading={downloadingId === invoice.import_id}
              leftIcon={<Download className="h-4 w-4" />}
              onClick={() => void handleDownload(invoice)}
            >
              Download
            </Button>
          </div>
        ))}
      </div>
    </section>
  );
}
