import { useEffect, useState } from "react";
import { PageSummary, Select, extCall, money } from "../.hub/crates/hub-app/src/kit";

// Shipping charges from her UPS invoices, one line per tracking number. A charge whose tracking
// number is on a job's delivery lands on that job; she picks the job for the rest. Charges on a
// job are its Shipping Cost in the Job Cost Tracker.

export type Charge = {
  id: number;
  tracking: string;
  invoiceNo: string;
  invoiceDate: string;
  shipDate: string;
  shipFrom: string;
  shipTo: string;
  service: string;
  amount: number;
  invoiceId: number | null;
  job: string;
};
export type ShippingBoard = { charges: Charge[]; jobs: { id: number; number: string; title: string }[]; unmatched: number; total: number; imported?: number };

export type Tracking = { tracking: string; status: string; delivered: boolean; deliveredOn: string; lastActivity: string; checkedAt: number };
let trackingCache: Promise<Map<string, Tracking>> | null = null;

/** UPS status for one tracking number, read once per screen from the last UPS sync. */
export function TrackingStatus({ tracking }: { tracking: string }) {
  const [status, setStatus] = useState<Tracking | undefined>();
  useEffect(() => {
    const key = tracking.trim().toUpperCase();
    if (!key.startsWith("1Z")) return;
    trackingCache ??= extCall<{ tracking: Tracking[] }>("ext.production.tracking")
      .then((r) => new Map(r.tracking.map((t) => [t.tracking, t])))
      .catch(() => new Map());
    void trackingCache.then((map) => setStatus(map.get(key)));
    return () => {
      trackingCache = null;
    };
  }, [tracking]);
  if (!status) return null;
  return (
    <span className={`text-sm ${status.delivered ? "text-teal" : "text-slate"}`} title={status.lastActivity}>
      UPS: {status.status}
      {status.deliveredOn ? ` ${status.deliveredOn}` : ""}
    </span>
  );
}

export function ChargeTable({ board, onAssign }: { board: ShippingBoard; onAssign: (id: number, job: number | null) => void }) {
  return (
    <div className="overflow-x-auto">
      <table className="min-w-max text-sm">
        <thead>
          <tr className="text-left text-slate">
            {["Ship date", "Tracking number", "UPS status", "UPS invoice", "From", "To", "Service", "Charge", "Job"].map((name) => (
              <th key={name} className="px-2 py-1 font-medium">
                {name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {board.charges.map((charge) => (
            <tr key={charge.id} className="border-t border-slate/20">
              <td className="px-2 py-1">{charge.shipDate}</td>
              <td className="px-2 py-1">{charge.tracking}</td>
              <td className="px-2 py-1">
                <TrackingStatus tracking={charge.tracking} />
              </td>
              <td className="px-2 py-1">{charge.invoiceNo}</td>
              <td className="px-2 py-1">{charge.shipFrom}</td>
              <td className="px-2 py-1">{charge.shipTo}</td>
              <td className="px-2 py-1">{charge.service}</td>
              <td className="px-2 py-1">{money(charge.amount)}</td>
              <td className="px-2 py-1">
                <Select label={`Job for ${charge.tracking}`} value={charge.invoiceId ?? ""} onChange={(event) => onAssign(charge.id, event.target.value ? Number(event.target.value) : null)}>
                  <option value="">Not on a job</option>
                  {board.jobs.map((job) => (
                    <option key={job.id} value={job.id}>
                      {job.number} {job.title}
                    </option>
                  ))}
                </Select>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function Shipping() {
  const [board, setBoard] = useState<ShippingBoard | null>(null);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const fail = (reason: unknown) => setError(String(reason));
  useEffect(() => {
    extCall<ShippingBoard>("ext.production.shipping").then(setBoard).catch(fail);
  }, []);
  const onImport = async (file: File | undefined) => {
    if (!file) return;
    try {
      const next = await extCall<ShippingBoard>("ext.production.shipping_import", { bytes: Array.from(new Uint8Array(await file.arrayBuffer())) });
      setBoard(next);
      setError("");
      setMessage(`${next.imported ?? 0} tracking numbers read from ${file.name}.`);
    } catch (reason) {
      fail(reason);
    }
  };
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone={board && board.unmatched > 0 ? "warn" : "ok"}
        status={board ? `${board.charges.length} UPS shipments, ${money(board.total)}. ${board.unmatched} not on a job yet.` : "Reading your shipping charges."}
        todo="Export each UPS invoice from the UPS Billing Center as CSV or Excel and import it here. Pick the job for any line not matched."
        then="Charges on a job count as its Shipping Cost in the Job Cost Tracker."
      />
      <div className="flex flex-wrap items-center gap-3">
        <label className="cursor-pointer rounded border border-navy px-3 py-2 text-navy">
          Import a UPS invoice (CSV or Excel)
          <input type="file" accept=".csv,.xlsx,.xls" className="sr-only" onChange={(event) => onImport(event.target.files?.[0])} />
        </label>
        {message && <span className="text-sm text-slate">{message}</span>}
      </div>
      {error && <p className="text-coral">{error}</p>}
      {board && <ChargeTable board={board} onAssign={(id, job) => extCall<ShippingBoard>("ext.production.shipping_assign", { id, job }).then(setBoard).catch(fail)} />}
    </div>
  );
}
