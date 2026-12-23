import { useEffect, useState } from "react";
import { Button, PageSummary, Select, extCall, money } from "../.hub/crates/hub-app/src/kit";

// Payments from Stripe and Square. One that names an invoice is already recorded on it. The rest
// wait here: she picks the invoice (a suggestion is filled in) and records it, or sets it aside.

export type Payment = {
  id: number;
  source: string;
  sourceId: string;
  amount: number;
  paidOn: string;
  description: string;
  payerName: string;
  payerEmail: string;
  status: string;
  invoiceId: number | null;
  invoice: string;
  note: string;
  connection: string;
};
export type PaymentsBoard = { waiting: Payment[]; recorded: Payment[]; setAside: Payment[]; openInvoices: { id: number; label: string }[] };

export function Waiting({ board, onRecord, onSetAside }: { board: PaymentsBoard; onRecord: (id: number, invoiceId: number) => void; onSetAside: (id: number) => void }) {
  const [pick, setPick] = useState<Record<number, number>>({});
  if (board.waiting.length === 0) return <p className="text-sm text-slate">Nothing waiting. Every payment is on its invoice or set aside.</p>;
  return (
    <table className="w-full text-sm">
      <thead>
        <tr className="text-left text-slate">
          {["Paid", "Amount", "From", "Description", "Invoice", ""].map((name) => (
            <th key={name} className="px-2 py-1 font-medium">
              {name}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {board.waiting.map((p) => {
          const chosen = pick[p.id] ?? p.invoiceId ?? 0;
          return (
            <tr key={p.id} className="border-t border-slate/20 align-top">
              <td className="px-2 py-1">
                {p.paidOn}
                <div className="text-xs text-slate">{p.connection}</div>
              </td>
              <td className="px-2 py-1">{money(p.amount)}</td>
              <td className="px-2 py-1">{p.payerName || p.payerEmail || "Not given"}</td>
              <td className="px-2 py-1">
                {p.description}
                {p.note && <div className="text-xs text-slate">{p.note}</div>}
              </td>
              <td className="px-2 py-1">
                <Select label={`Invoice for ${money(p.amount)} on ${p.paidOn}`} value={chosen || ""} onChange={(e) => setPick({ ...pick, [p.id]: Number(e.target.value) })}>
                  <option value="">Pick the invoice</option>
                  {board.openInvoices.map((i) => (
                    <option key={i.id} value={i.id}>
                      {i.label}
                    </option>
                  ))}
                </Select>
              </td>
              <td className="px-2 py-1 whitespace-nowrap">
                <div className="flex gap-2">
                  <Button disabled={!chosen} onClick={() => onRecord(p.id, chosen)}>
                    Record
                  </Button>
                  <Button variant="secondary" onClick={() => onSetAside(p.id)}>
                    Not an invoice
                  </Button>
                </div>
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

export function CardPayments() {
  const [board, setBoard] = useState<PaymentsBoard | null>(null);
  const [error, setError] = useState("");
  const fail = (reason: unknown) => setError(String(reason));
  const load = () => extCall<PaymentsBoard>("ext.connect.payments").then(setBoard).catch(fail);
  useEffect(() => {
    void load();
  }, []);
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone={board && board.waiting.length > 0 ? "warn" : "ok"}
        status={board ? `${board.waiting.length} payments waiting. ${board.recorded.length} recorded on invoices.` : "Reading your payments."}
        todo="Put the invoice number in the Stripe or Square description and it records itself. Otherwise pick the invoice here."
        then="A paid invoice lifts the hold on its delivery."
      />
      <div>
        <Button onClick={() => extCall("ext.connect.sync").then(load).catch(fail)}>Check Stripe and Square now</Button>
      </div>
      {error && <p className="text-coral">{error}</p>}
      {board && (
        <>
          <Waiting
            board={board}
            onRecord={(id, invoiceId) => extCall<PaymentsBoard>("ext.connect.payment_record", { id, invoiceId }).then(setBoard).catch(fail)}
            onSetAside={(id) => extCall<PaymentsBoard>("ext.connect.payment_set_aside", { id }).then(setBoard).catch(fail)}
          />
          <details>
            <summary className="cursor-pointer text-sm text-navy">Recorded ({board.recorded.length})</summary>
            <ul className="text-sm">
              {board.recorded.map((p) => (
                <li key={p.id}>
                  {p.paidOn}. {money(p.amount)} on {p.invoice}. {p.note}
                </li>
              ))}
            </ul>
          </details>
          <details>
            <summary className="cursor-pointer text-sm text-navy">Set aside ({board.setAside.length})</summary>
            <ul className="text-sm">
              {board.setAside.map((p) => (
                <li key={p.id}>
                  {p.paidOn}. {money(p.amount)}. {p.description}. {p.note}
                </li>
              ))}
            </ul>
          </details>
        </>
      )}
    </div>
  );
}
