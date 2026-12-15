// Purchase orders. Pick an invoice, name a vendor beside each line that goes out, and FAB makes one
// purchase order per vendor, numbered after the invoice, at cost. A vendor sees cost only.
import { useEffect, useState } from "react";
import { Button, CopyOverlay, PageSummary, Select, TextInput, day, extCall, money } from "../.hub/crates/hub-app/src/kit";

type PoRow = { id: number; number: string; invoiceId: number; invoiceNumber: string; vendor: string; status: string; cost: number };
type Board = { invoices: { id: number; number: string; title: string; status: string }[]; vendors: string[]; statuses: string[]; purchaseOrders: PoRow[] };
type InvoiceLines = { id: number; number: string; title: string; lines: { label: string; qty: number; unitCost: number }[]; purchaseOrders: PoRow[] };
export type PurchaseOrder = {
  id: number;
  number: string;
  invoiceNumber: string;
  vendor: string;
  status: string;
  shipTo: string;
  notes: string;
  lines: { label: string; qty: number; unitCost: number }[];
  cost: number;
  createdAt: number;
};

export function PoCopyView({ po }: { po: PurchaseOrder }) {
  return (
    <article className="print-area flex flex-col gap-4 bg-white p-8 text-ink">
      <header className="flex flex-wrap justify-between gap-4 border-b border-navy pb-4">
        <p className="text-xl font-semibold">Purchase order {po.number}</p>
        <p>{day(po.createdAt)}</p>
        <p className="w-full">To: {po.vendor}</p>
        {po.shipTo && <p className="w-full">Ship to: {po.shipTo}</p>}
      </header>
      <table className="w-full text-left">
        <thead>
          <tr className="border-b border-slate/40">
            <th>Item</th>
            <th className="text-right">Qty</th>
            <th className="text-right">Cost each</th>
            <th className="text-right">Amount</th>
          </tr>
        </thead>
        <tbody>
          {po.lines.map((line, index) => (
            <tr key={index} className="border-b border-slate/20">
              <td>{line.label}</td>
              <td className="text-right">{line.qty}</td>
              <td className="text-right">{money(line.unitCost)}</td>
              <td className="text-right">{money(line.unitCost * line.qty)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="ml-auto font-semibold">Total {money(po.cost)}</p>
      {po.notes && <p>{po.notes}</p>}
    </article>
  );
}

export function AssignVendors({
  invoice,
  vendors,
  error,
  onMake,
  onBack,
}: {
  invoice: InvoiceLines;
  vendors: string[];
  error: string;
  onMake: (assignments: { line: number; vendor: string }[], shipTo: string) => void;
  onBack: () => void;
}) {
  const [chosen, setChosen] = useState<string[]>(invoice.lines.map(() => ""));
  const [shipTo, setShipTo] = useState("");
  return (
    <section className="flex max-w-4xl flex-col gap-3">
      <h1 className="text-2xl">
        Purchase orders for {invoice.number} {invoice.title}
      </h1>
      <p className="text-sm text-slate">Name a vendor beside each line that goes on a purchase order. One purchase order per vendor. A vendor sees cost only.</p>
      <table className="w-full text-left" aria-label="Invoice lines">
        <thead>
          <tr>
            <th>Item</th>
            <th>Qty</th>
            <th>Cost each</th>
            <th>Vendor</th>
          </tr>
        </thead>
        <tbody>
          {invoice.lines.map((line, index) => (
            <tr key={index} className="border-t border-slate/20">
              <td>{line.label}</td>
              <td>{line.qty}</td>
              <td>{money(line.unitCost)}</td>
              <td>
                <input
                  aria-label={`Vendor for line ${index + 1}`}
                  list="vendor-names"
                  className="w-56 rounded border border-slate/40 px-1"
                  value={chosen[index]}
                  onChange={(event) => setChosen(chosen.map((value, at) => (at === index ? event.target.value : value)))}
                />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <datalist id="vendor-names">
        {vendors.map((name) => (
          <option key={name} value={name} />
        ))}
      </datalist>
      <TextInput label="Ship to" value={shipTo} onChange={(event) => setShipTo(event.target.value)} />
      {error && <p className="text-coral">{error}</p>}
      <div className="flex gap-2">
        <Button onClick={() => onMake(chosen.map((vendor, line) => ({ line, vendor })).filter((item) => item.vendor.trim() !== ""), shipTo)}>Make purchase orders</Button>
        <Button variant="secondary" onClick={onBack}>
          Back
        </Button>
      </div>
      {invoice.purchaseOrders.length > 0 && <p>Already made: {invoice.purchaseOrders.map((po) => `${po.number} (${po.vendor})`).join(", ")}.</p>}
    </section>
  );
}

export default function PurchaseOrders() {
  const [board, setBoard] = useState<Board | null>(null);
  const [invoiceId, setInvoiceId] = useState("");
  const [invoice, setInvoice] = useState<InvoiceLines | null>(null);
  const [po, setPo] = useState<PurchaseOrder | null>(null);
  const [error, setError] = useState("");
  const fail = (value: unknown) => setError(typeof value === "string" ? value : "That did not work.");
  function load() {
    extCall<Board>("ext.orders.board").then(setBoard).catch(fail);
  }
  useEffect(load, []);

  const overlay = po && (
    <CopyOverlay onClose={() => setPo(null)}>
      <PoCopyView po={po} />
    </CopyOverlay>
  );

  if (invoice && board) {
    return (
      <>
        <AssignVendors
          key={`${invoice.id}-${invoice.purchaseOrders.length}`}
          invoice={invoice}
          vendors={board.vendors}
          error={error}
          onMake={(assignments, shipTo) =>
            extCall("ext.orders.make", { invoiceId: invoice.id, assignments, shipTo })
              .then(() => {
                setError("");
                setInvoice(null);
                load();
              })
              .catch(fail)
          }
          onBack={() => {
            setInvoice(null);
            setError("");
          }}
        />
        {overlay}
      </>
    );
  }

  const rows = board?.purchaseOrders ?? [];
  const open = rows.filter((row) => row.status !== "received").length;
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone={open > 0 ? "warn" : "ok"}
        status={open > 0 ? `${open} purchase order${open === 1 ? " is" : "s are"} not received yet.` : "Every purchase order is received."}
        todo="Pick an invoice and name the vendor for each line that goes out."
        then="Receive what comes in on the Production page."
      />
      {error && <p className="text-coral">{error}</p>}
      <div className="flex flex-wrap items-end gap-2">
        <Select label="Invoice" value={invoiceId} onChange={(event) => setInvoiceId(event.target.value)}>
          <option value="">Pick an invoice</option>
          {(board?.invoices ?? []).map((item) => (
            <option key={item.id} value={String(item.id)}>
              {item.number} {item.title}
            </option>
          ))}
        </Select>
        <Button
          variant="secondary"
          onClick={() => {
            if (!invoiceId) return;
            extCall<InvoiceLines>("ext.orders.invoice", { invoiceId: Number(invoiceId) }).then(setInvoice).catch(fail);
          }}
        >
          Assign vendors
        </Button>
      </div>
      {rows.length === 0 ? (
        <p>No purchase orders yet.</p>
      ) : (
        <table className="w-full text-left">
          <thead>
            <tr>
              <th>Number</th>
              <th>Vendor</th>
              <th>Cost</th>
              <th>Status</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <tr key={row.id} className="border-t border-slate/20">
                <td>
                  <button type="button" className="text-navy underline" onClick={() => extCall<PurchaseOrder>("ext.orders.get", { id: row.id }).then(setPo).catch(fail)}>
                    {row.number}
                  </button>
                </td>
                <td>{row.vendor}</td>
                <td>{money(row.cost)}</td>
                <td>
                  <select
                    aria-label={`Status of ${row.number}`}
                    className="rounded border border-slate/40 px-1"
                    value={row.status}
                    onChange={(event) => extCall("ext.orders.mark", { id: row.id, status: event.target.value }).then(load).catch(fail)}
                  >
                    {(board?.statuses ?? []).map((status) => (
                      <option key={status} value={status}>
                        {status}
                      </option>
                    ))}
                  </select>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {overlay}
    </div>
  );
}
