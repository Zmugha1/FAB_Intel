import { useState } from "react";
import { Button, CopyOverlay, Letterhead, extCall, money, type DocBusiness, type DocParty } from "../.hub/crates/hub-app/src/kit";

// The sales order for an accepted quote: what was ordered and at what price, when it is needed,
// what is paid and due, and her own terms, on her letterhead, for the customer to sign.

export type SalesOrder = {
  number: string;
  invoiceNumber: string;
  title: string;
  business: DocBusiness | null;
  customer: DocParty;
  inHands: string;
  lines: { label: string; description: string; qty: number; unitPrice: number; total: number }[];
  subtotal: number;
  discount: number;
  tax: number;
  total: number;
  paid: number;
  balance: number;
  terms: string[];
};

const today = () => new Date().toISOString().slice(0, 10);

export function SalesOrderView({ order }: { order: SalesOrder }) {
  const row = (label: string, value: number, bold = false) => (
    <div className={`flex justify-between ${bold ? "font-semibold" : ""}`}>
      <span>{label}</span>
      <span>{money(value)}</span>
    </div>
  );
  return (
    <article className="print-area flex flex-col gap-4 bg-white p-8 text-sm text-ink" aria-label="Sales order">
      <Letterhead business={order.business} kind="Sales order" number={order.number} date={today()} customer={order.customer} />
      <p>
        <span className="font-semibold">{order.title}</span>
        {order.inHands && <span className="ml-3 text-slate">In hands {order.inHands}</span>}
        <span className="ml-3 text-slate">Invoice {order.invoiceNumber}</span>
      </p>
      <table className="w-full text-left">
        <thead>
          <tr className="border-b border-navy">
            <th className="py-1">Item</th>
            <th className="py-1 text-right">Qty</th>
            <th className="py-1 text-right">Price</th>
            <th className="py-1 text-right">Total</th>
          </tr>
        </thead>
        <tbody>
          {order.lines.map((line, index) => (
            <tr key={index} className="border-b border-slate/20 align-top">
              <td className="py-2">
                <p className="font-semibold">{line.label}</p>
                {line.description && <p className="whitespace-pre-line">{line.description}</p>}
              </td>
              <td className="py-2 text-right">{line.qty}</td>
              <td className="py-2 text-right">{money(line.unitPrice)}</td>
              <td className="py-2 text-right">{money(line.total)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className="ml-auto flex w-64 flex-col gap-1">
        {row("Subtotal", order.subtotal)}
        {order.discount > 0 && row("Discount", -order.discount)}
        {order.tax > 0 && row("Tax", order.tax)}
        {row("Total", order.total, true)}
        {row("Paid", order.paid)}
        {row("Balance due", order.balance, true)}
      </div>
      <section className="flex flex-col gap-1">
        <p className="font-semibold">Terms</p>
        {order.terms.map((line) => (
          <p key={line}>{line}</p>
        ))}
      </section>
      <div className="mt-8 grid grid-cols-3 gap-6">
        <p className="col-span-2 border-t border-ink pt-1">Accepted by (signature)</p>
        <p className="border-t border-ink pt-1">Date</p>
        <p className="col-span-2 mt-6 border-t border-ink pt-1">Print name</p>
      </div>
    </article>
  );
}

export function SalesOrderButton({ invoiceId }: { invoiceId: number }) {
  const [order, setOrder] = useState<SalesOrder | null>(null);
  const [error, setError] = useState("");
  return (
    <section className="flex items-center gap-3" aria-label="Sales order">
      <Button variant="secondary" onClick={() => extCall<SalesOrder>("ext.orders.sales_order", { id: invoiceId }).then(setOrder).catch((reason) => setError(String(reason)))}>
        Sales order
      </Button>
      {error && <span className="text-coral">{error}</span>}
      {order && (
        <CopyOverlay onClose={() => setOrder(null)}>
          <SalesOrderView order={order} />
        </CopyOverlay>
      )}
    </section>
  );
}
