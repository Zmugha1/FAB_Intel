// Purchase orders. Pick an invoice, name a vendor beside each line that goes out, and FAB makes one
// purchase order per vendor, numbered after the invoice, at cost. A vendor sees cost only.
import { useEffect, useState } from "react";
import { PastPos } from "./PastPos";
import { Button, CopyOverlay, LetterheadImage, PageSummary, Select, TextInput, day, extCall, money, type DocBusiness } from "../.hub/crates/hub-app/src/kit";

type PoRow = { id: number; number: string; invoiceId: number; invoiceNumber: string; vendor: string; status: string; cost: number; approvedBy?: string };
type Board = { invoices: { id: number; number: string; title: string; status: string }[]; vendors: string[]; statuses: string[]; purchaseOrders: PoRow[] };
type InvoiceLines = { id: number; number: string; title: string; lines: { label: string; qty: number; unitCost: number }[]; purchaseOrders: PoRow[] };
export type Vendor = {
  name: string;
  address: string;
  phone: string;
  phone2: string;
  email: string;
  customerNo: string;
  shipVia: string;
  fob: string;
  shippingTerms: string;
  payment: string;
  notes: string;
};
export type Party = { attn: string; name: string; address: string; phone: string; email: string };
export type PoLine = { label: string; qty: number; unitCost: number; itemNo: string; description: string };
export type PurchaseOrder = {
  id: number;
  number: string;
  invoiceNumber: string;
  vendor: string;
  status: string;
  shipTo: string;
  notes: string;
  lines: PoLine[];
  cost: number;
  createdAt: number;
  shipVia: string;
  fob: string;
  shippingTerms: string;
  payment: string;
  deliveryDate: string;
  remarks: string;
  tax: number;
  shipping: number;
  other: number;
  total: number;
  authorizedBy: string;
  vendorDetail: Vendor;
  billTo?: Party;
  business?: DocBusiness | null;
};

function PartyBlock({ title, party, override }: { title: string; party?: Party; override?: string }) {
  return (
    <div>
      <p className="bg-navy px-2 py-1 text-xs font-semibold uppercase tracking-wide text-white">{title}</p>
      <div className="px-2 py-1">
        {override ? (
          <p className="whitespace-pre-line">{override}</p>
        ) : (
          party && (
            <>
              {party.attn && <p>ATTN: {party.attn}</p>}
              <p>{party.name}</p>
              {party.address && <p className="whitespace-pre-line">{party.address}</p>}
              {party.phone && <p>{party.phone}</p>}
              {party.email && <p>{party.email}</p>}
            </>
          )
        )}
      </div>
    </div>
  );
}

/** Her purchase order layout (PO B290): vendor, date and number, Bill To and Ship To, the terms row,
 * items with their description lines, totals, remarks, and the authorized signature. Cost only. */
export function PoCopyView({ po }: { po: PurchaseOrder }) {
  const vendor = po.vendorDetail;
  const terms = [
    ["Ship via", po.shipVia],
    ["FOB", po.fob],
    ["Shipping terms", po.shippingTerms],
    ["Payment", po.payment],
    ["Delivery date", po.deliveryDate],
  ];
  return (
    <article className="print-area flex flex-col gap-4 bg-white p-8 text-sm text-ink">
      <LetterheadImage business={po.business ?? null} />
      <header className="flex justify-between gap-4">
        <div>
          <p className="mb-2 text-2xl font-bold tracking-wide text-navy">PURCHASE ORDER</p>
          <p className="font-semibold">{vendor.name || po.vendor}</p>
          {vendor.address && <p className="whitespace-pre-line">{vendor.address}</p>}
          {vendor.phone && <p>{vendor.phone}</p>}
          {vendor.phone2 && <p>{vendor.phone2}</p>}
          {vendor.email && <p>{vendor.email}</p>}
        </div>
        <div className="w-48 text-right">
          <p className="text-xs uppercase text-slate">Date</p>
          <p>{day(po.createdAt)}</p>
          <p className="mt-1 text-xs uppercase text-slate">Purchase order no.</p>
          <p className="font-semibold">{po.number}</p>
          {vendor.customerNo && (
            <>
              <p className="mt-1 text-xs uppercase text-slate">Customer no.</p>
              <p>{vendor.customerNo}</p>
            </>
          )}
        </div>
      </header>
      <div className="grid grid-cols-2 gap-6">
        <PartyBlock title="Bill to" party={po.billTo} />
        <PartyBlock title="Ship to" party={po.billTo} override={po.shipTo || undefined} />
      </div>
      <table className="w-full table-fixed text-center">
        <thead>
          <tr className="bg-navy text-xs uppercase text-white">
            {terms.map(([label]) => (
              <th key={label} className="px-1 py-1">{label}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          <tr className="border-b border-slate/40">
            {terms.map(([label, value]) => (
              <td key={label} className="px-1 py-1">{value}</td>
            ))}
          </tr>
        </tbody>
      </table>
      <table className="w-full text-left">
        <thead>
          <tr className="bg-navy text-xs uppercase text-white">
            <th className="px-1 py-1">Item no.</th>
            <th className="px-1 py-1">Description</th>
            <th className="px-1 py-1 text-right">Qty</th>
            <th className="px-1 py-1 text-right">Unit price</th>
            <th className="px-1 py-1 text-right">Total</th>
          </tr>
        </thead>
        <tbody>
          {po.lines.map((line, index) => (
            <tr key={index} className="border-b border-slate/20 align-top">
              <td className="px-1 py-1">{line.itemNo}</td>
              <td className="px-1 py-1">
                <p>{line.label}</p>
                {line.description && <p className="whitespace-pre-line">{line.description}</p>}
              </td>
              <td className="px-1 py-1 text-right">{line.qty}</td>
              <td className="px-1 py-1 text-right">{money(line.unitCost)}</td>
              <td className="px-1 py-1 text-right">{money(line.unitCost * line.qty)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className="flex justify-between gap-6">
        <div className="flex-1">
          {po.remarks && (
            <p>
              <span className="font-semibold">Remarks / Instructions: </span>
              {po.remarks}
            </p>
          )}
          {po.notes && <p className="mt-1 whitespace-pre-line">{po.notes}</p>}
        </div>
        <div className="flex w-64 flex-col gap-1">
          {[
            ["Subtotal", po.cost],
            ["Tax", po.tax],
            ["Shipping / handling", po.shipping],
            ["Other", po.other],
          ].map(([label, value]) => (
            <p key={label as string} className="flex justify-between">
              <span className="uppercase text-slate">{label}</span>
              <span>{money(value as number)}</span>
            </p>
          ))}
          <p className="flex justify-between border-t border-navy pt-1 font-semibold">
            <span>TOTAL</span>
            <span>{money(po.total)}</span>
          </p>
        </div>
      </div>
      <p className="text-center font-semibold">THANK YOU</p>
      <div className="flex justify-between border-t border-slate/40 pt-2">
        <p>
          <span className="text-slate">Date </span>
          {day(po.createdAt)}
        </p>
        <p>
          <span className="text-slate">Authorized signature </span>
          {po.authorizedBy}
        </p>
      </div>
      {po.billTo && (po.billTo.phone || po.billTo.email) && (
        <p className="text-center text-xs text-slate">
          For questions concerning this purchase order, please contact {[po.billTo.attn, po.billTo.phone, po.billTo.email].filter(Boolean).join(", ")}.
        </p>
      )}
    </article>
  );
}

/** What a person sets before the order goes out, and the vendor's lines for next time. */
export function PoDetailsForm({ po, onSave, onSaveVendor }: { po: PurchaseOrder; onSave: (header: Record<string, unknown>) => void; onSaveVendor: (vendor: Vendor) => void }) {
  const [header, setHeader] = useState({
    shipTo: po.shipTo,
    shipVia: po.shipVia,
    fob: po.fob,
    shippingTerms: po.shippingTerms,
    payment: po.payment,
    deliveryDate: po.deliveryDate,
    remarks: po.remarks,
    notes: po.notes,
    tax: String(po.tax),
    shipping: String(po.shipping),
    other: String(po.other),
    authorizedBy: po.authorizedBy,
  });
  const [lines, setLines] = useState(po.lines.map((line) => ({ itemNo: line.itemNo, description: line.description })));
  const [vendor, setVendor] = useState<Vendor>({ ...po.vendorDetail, name: po.vendorDetail.name || po.vendor });
  const field = (key: keyof typeof header, label: string) => <TextInput label={label} value={header[key]} onChange={(event) => setHeader({ ...header, [key]: event.target.value })} />;
  const vendorField = (key: keyof Vendor, label: string) => <TextInput label={label} value={vendor[key]} onChange={(event) => setVendor({ ...vendor, [key]: event.target.value })} />;
  return (
    <section className="no-print mx-auto mb-4 flex max-w-4xl flex-col gap-3 rounded-lg border border-slate/30 bg-white p-4">
      <details open={!po.vendorDetail.address}>
        <summary className="cursor-pointer font-semibold text-navy">Vendor details for {vendor.name}</summary>
        <div className="mt-2 grid grid-cols-1 gap-2 md:grid-cols-3">
          <label className="flex flex-col text-sm md:col-span-3">
            <span className="text-slate">Address</span>
            <textarea aria-label="Vendor address" rows={2} className="border border-slate/50 px-2 py-1" value={vendor.address} onChange={(event) => setVendor({ ...vendor, address: event.target.value })} />
          </label>
          {vendorField("phone", "Phone")}
          {vendorField("phone2", "Second phone")}
          {vendorField("email", "Email")}
          {vendorField("customerNo", "Your customer no. with them")}
          {vendorField("shipVia", "Ship via, usually")}
          {vendorField("fob", "FOB, usually")}
          {vendorField("shippingTerms", "Shipping terms, usually")}
          {vendorField("payment", "Payment, usually")}
        </div>
        <Button variant="secondary" onClick={() => onSaveVendor(vendor)}>
          Save vendor details
        </Button>
      </details>
      <h2 className="font-semibold text-navy">This order</h2>
      <div className="grid grid-cols-1 gap-2 md:grid-cols-3">
        {field("shipVia", "Ship via")}
        {field("fob", "FOB")}
        {field("shippingTerms", "Shipping terms")}
        {field("payment", "Payment")}
        {field("deliveryDate", "Delivery date (YYYY-MM-DD or ASAP)")}
        {field("authorizedBy", "Authorized signature")}
        {field("tax", "Tax")}
        {field("shipping", "Shipping / handling")}
        {field("other", "Other")}
      </div>
      <label className="flex flex-col text-sm">
        <span className="text-slate">Ship to, when not your office</span>
        <textarea aria-label="Ship to" rows={2} className="border border-slate/50 px-2 py-1" value={header.shipTo} onChange={(event) => setHeader({ ...header, shipTo: event.target.value })} />
      </label>
      {field("remarks", "Remarks / instructions")}
      {po.lines.map((line, index) => (
        <div key={index} className="grid grid-cols-1 gap-2 md:grid-cols-4">
          <TextInput label={`Item no. for ${line.label}`} value={lines[index].itemNo} onChange={(event) => setLines(lines.map((row, at) => (at === index ? { ...row, itemNo: event.target.value } : row)))} />
          <label className="flex flex-col text-sm md:col-span-3">
            <span className="text-slate">Description lines for {line.label}</span>
            <textarea
              aria-label={`Description for ${line.label}`}
              rows={2}
              className="border border-slate/50 px-2 py-1"
              value={lines[index].description}
              onChange={(event) => setLines(lines.map((row, at) => (at === index ? { ...row, description: event.target.value } : row)))}
            />
          </label>
        </div>
      ))}
      <Button
        onClick={() =>
          onSave({ ...header, tax: Number(header.tax || 0), shipping: Number(header.shipping || 0), other: Number(header.other || 0), lines })
        }
      >
        Save this order
      </Button>
    </section>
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
      <PoDetailsForm
        key={`${po.id}-${po.vendorDetail.address}`}
        po={po}
        onSave={(header) => extCall<PurchaseOrder>("ext.orders.save", { id: po.id, header }).then(setPo).catch(fail)}
        onSaveVendor={(vendor) =>
          extCall("ext.orders.vendor_save", { vendor })
            .then(() => extCall<PurchaseOrder>("ext.orders.get", { id: po.id }))
            .then(setPo)
            .catch(fail)
        }
      />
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
        status={rows.length === 0 ? "No purchase orders yet." : open > 0 ? `${open} purchase order${open === 1 ? " is" : "s are"} not received yet.` : "Every purchase order is received."}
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
              <th>Approval</th>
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
                <td className="text-sm">
                  {row.approvedBy ? (
                    <span className="text-slate">Approved by {row.approvedBy}</span>
                  ) : (
                    <span className="flex items-center gap-2">
                      <span className="text-coral">Waits for the owner's approval</span>
                      <button type="button" className="text-navy underline" onClick={() => extCall("ext.orders.approve", { id: row.id }).then(load).catch(fail)}>
                        Approve
                      </button>
                    </span>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <PastPos />
      {overlay}
    </div>
  );
}
