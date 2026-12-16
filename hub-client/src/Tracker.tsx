import { useEffect, useState } from "react";
import { Button, PageSummary, extCall, money } from "../.hub/crates/hub-app/src/kit";

// Job cost tracker in the owner's own columns (her job cost workbook). Every job, from before FAB
// Intel (imported from her workbook) and in FAB Intel (from invoices, purchase orders and the costs
// added on Production). Export writes her layout with her formulas. Commission shows to the owner
// only; the server leaves it out for everyone else.

export type TrackerRow = {
  source: "app" | "imported";
  invoiceId: number | null;
  orderDate: string;
  jobNo: string;
  client: string;
  totalSale: number | null;
  salesTax: number;
  shippingBilled: number;
  netRevenue: number | null;
  vendor1: string;
  vendor1Cost: number;
  vendor2: string;
  vendor2Cost: number;
  decorationType: string;
  decorationFee: number;
  digitizingFee: number;
  setupFee: number;
  lessThanMin: number;
  shippingCost: number;
  additionalFees: number;
  feeNotes: string;
  totalCosts: number | null;
  netProfit: number | null;
  margin: number | null;
  commission: number | null;
};
export type TrackerTotals = { netRevenue: number; totalCosts: number; netProfit: number; margin: number | null; jobs: number; commission: number | null };
export type TrackerBoard = { rows: TrackerRow[]; totals: TrackerTotals; owner: boolean; imported?: number };

/** Where an added cost goes in her sheet. Same ids as the server's list. */
export const COST_CATEGORIES: { id: string; label: string }[] = [
  { id: "vendor", label: "Vendor cost" },
  { id: "decoration", label: "Decoration fee" },
  { id: "digitizing", label: "Digitizing fee" },
  { id: "setup", label: "Set up fee" },
  { id: "less_than_min", label: "Less than minimum" },
  { id: "shipping", label: "Shipping cost" },
  { id: "additional", label: "Additional fees" },
];

const percent = (value: number | null) => (value === null ? "" : `${(value * 100).toFixed(1)}%`);
const cash = (value: number | null) => (value === null ? "" : money(value));
const zeroBlank = (value: number) => (value === 0 ? "" : money(value));

async function fileBytes(file: File): Promise<number[]> {
  return Array.from(new Uint8Array(await file.arrayBuffer()));
}

function saveBytes(out: { fileName: string; mime: string; bytes: number[] }) {
  const url = URL.createObjectURL(new Blob([new Uint8Array(out.bytes)], { type: out.mime }));
  const link = document.createElement("a");
  link.href = url;
  link.download = out.fileName;
  link.click();
  URL.revokeObjectURL(url);
}

export function TrackerTable({ board }: { board: TrackerBoard }) {
  const { rows, totals, owner } = board;
  const head = [
    "Order Date", "Job / Order #", "Client / Project Name", "Total Sale", "Sales Tax", "Shipping Billed", "Net Revenue", "Vendor 1 & PO #",
    "Vendor 1 Cost", "Vendor 2 & PO #", "Vendor 2 Cost", "Decoration Type", "Decoration Fee", "Digitizing Fee", "Set Up Fee",
    "Less Than Min", "Shipping Cost", "Additional Fees", "Fee Notes / Reason", "Total Job Costs", "Net Profit", "Profit Margin",
    ...(owner ? ["Commission"] : []),
  ];
  return (
    <div className="flex flex-col gap-4">
      <dl className="grid grid-cols-2 gap-3 sm:grid-cols-5" aria-label="Summary">
        {[
          ["Total net revenue", money(totals.netRevenue)],
          ["Total job costs", money(totals.totalCosts)],
          ["Net profit", money(totals.netProfit)],
          ["Profit margin", percent(totals.margin)],
          ["Total jobs", String(totals.jobs)],
        ].map(([label, value]) => (
          <div key={label} className="rounded border border-slate/30 bg-white p-3">
            <dt className="text-sm text-slate">{label}</dt>
            <dd className="text-lg font-semibold">{value}</dd>
          </div>
        ))}
      </dl>
      <div className="overflow-x-auto">
        <table className="min-w-max text-sm">
          <thead>
            <tr className="text-left text-slate">
              {head.map((name) => (
                <th key={name} className="px-2 py-1 font-medium">
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <tr key={`${row.source}-${row.jobNo}`} className="border-t border-slate/20">
                <td className="px-2 py-1">{row.orderDate}</td>
                <td className="px-2 py-1">{row.jobNo}</td>
                <td className="px-2 py-1">{row.client}</td>
                <td className="px-2 py-1">{cash(row.totalSale)}</td>
                <td className="px-2 py-1">{zeroBlank(row.salesTax)}</td>
                <td className="px-2 py-1">{zeroBlank(row.shippingBilled)}</td>
                <td className="px-2 py-1">{cash(row.netRevenue)}</td>
                <td className="px-2 py-1">{row.vendor1}</td>
                <td className="px-2 py-1">{zeroBlank(row.vendor1Cost)}</td>
                <td className="px-2 py-1">{row.vendor2}</td>
                <td className="px-2 py-1">{zeroBlank(row.vendor2Cost)}</td>
                <td className="px-2 py-1">{row.decorationType}</td>
                <td className="px-2 py-1">{zeroBlank(row.decorationFee)}</td>
                <td className="px-2 py-1">{zeroBlank(row.digitizingFee)}</td>
                <td className="px-2 py-1">{zeroBlank(row.setupFee)}</td>
                <td className="px-2 py-1">{zeroBlank(row.lessThanMin)}</td>
                <td className="px-2 py-1">{zeroBlank(row.shippingCost)}</td>
                <td className="px-2 py-1">{zeroBlank(row.additionalFees)}</td>
                <td className="px-2 py-1">{row.feeNotes}</td>
                <td className="px-2 py-1">{cash(row.totalCosts)}</td>
                <td className={`px-2 py-1 font-semibold ${row.netProfit !== null && row.netProfit < 0 ? "text-coral" : ""}`}>{cash(row.netProfit)}</td>
                <td className="px-2 py-1">{percent(row.margin)}</td>
                {owner && <td className="px-2 py-1">{cash(row.commission)}</td>}
              </tr>
            ))}
            <tr className="border-t-2 border-navy font-semibold">
              <td className="px-2 py-1" colSpan={6}>
                TOTAL / SUMMARY
              </td>
              <td className="px-2 py-1">{money(totals.netRevenue)}</td>
              <td colSpan={12} />
              <td className="px-2 py-1">{money(totals.totalCosts)}</td>
              <td className="px-2 py-1">{money(totals.netProfit)}</td>
              <td className="px-2 py-1">{percent(totals.margin)}</td>
              {owner && <td className="px-2 py-1">{cash(totals.commission)}</td>}
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  );
}

export function Tracker() {
  const [board, setBoard] = useState<TrackerBoard | null>(null);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const fail = (reason: unknown) => setError(String(reason));
  useEffect(() => {
    extCall<TrackerBoard>("ext.production.tracker").then(setBoard).catch(fail);
  }, []);
  const onImport = async (file: File | undefined) => {
    if (!file) return;
    setError("");
    try {
      const next = await extCall<TrackerBoard>("ext.production.tracker_import", { bytes: await fileBytes(file) });
      setBoard(next);
      setMessage(`${next.imported ?? 0} jobs read from ${file.name}.`);
    } catch (reason) {
      fail(reason);
    }
  };
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone={board && board.totals.netProfit < 0 ? "warn" : "ok"}
        status={board ? `${board.totals.jobs} job${board.totals.jobs === 1 ? "" : "s"}, net profit ${money(board.totals.netProfit)}.` : "Reading your jobs."}
        todo="Import your job cost workbook once. Add costs on each job in Production, in the column they belong in."
        then="Export to Excel gives your workbook back with your formulas."
      />
      <div className="flex flex-wrap items-center gap-3">
        <label className="cursor-pointer rounded border border-navy px-3 py-2 text-navy">
          Import my workbook
          <input type="file" accept=".xlsx,.xls" className="sr-only" onChange={(event) => onImport(event.target.files?.[0])} />
        </label>
        {board?.owner && (
          <Button onClick={() => extCall<{ fileName: string; mime: string; bytes: number[] }>("ext.production.tracker_export").then(saveBytes).catch(fail)}>Export to Excel</Button>
        )}
        {message && <span className="text-sm text-slate">{message}</span>}
      </div>
      {error && <p className="text-coral">{error}</p>}
      {board && <TrackerTable board={board} />}
    </div>
  );
}
