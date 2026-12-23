import { useEffect, useState } from "react";
import { Button, PageSummary, Select, TextArea, TextInput, extCall, money } from "../.hub/crates/hub-app/src/kit";
import { localDay } from "./Production";
import { AddToCalendar } from "./links";

// Her own terms with her values (restocking fee, payment before delivery, contract notice and fee),
// printed on every sales order, and her monthly service contracts: when each bills, and what ending
// one costs. Owner only.

export type Terms = { restockingPct: string; cancelText: string; paymentText: string; noticeDays: string; contractFeePct: string; contractText: string };
export type Contract = {
  id: number | null;
  customer: string;
  business: string;
  service: string;
  monthly: number;
  billDay: number;
  startOn: string;
  noticeDays: number | null;
  cancelFeePct: number | null;
  cancelRequestedOn: string;
  endsOn: string;
  notes: string;
  lastBilled?: string;
};
export type RulesBoard = {
  terms: Terms;
  printed: string[];
  contracts: Contract[];
  toBill: number[];
  businesses: string[];
  today: string;
  cancellation?: { endsOn: string; monthsLeftToBill: number; fee: number };
};

export function TermsForm({ terms, printed, onSave }: { terms: Terms; printed: string[]; onSave: (terms: Terms) => void }) {
  const [draft, setDraft] = useState(terms);
  const set = (patch: Partial<Terms>) => setDraft({ ...draft, ...patch });
  return (
    <section className="flex flex-col gap-3 rounded border border-slate/30 bg-white p-4" aria-label="Your terms">
      <h2 className="text-lg font-semibold text-navy">Your terms</h2>
      <div className="grid gap-2 md:grid-cols-3">
        <TextInput label="Restocking fee after an order ships (%)" value={draft.restockingPct} onChange={(event) => set({ restockingPct: event.target.value })} />
        <TextInput label="Notice to end a monthly contract (days)" value={draft.noticeDays} onChange={(event) => set({ noticeDays: event.target.value })} />
        <TextInput label="Fee to end a contract (% of one month, empty for none)" value={draft.contractFeePct} onChange={(event) => set({ contractFeePct: event.target.value })} />
      </div>
      <TextArea label="Cancellations and returns. {restocking} is your fee." rows={2} value={draft.cancelText} onChange={(event) => set({ cancelText: event.target.value })} />
      <TextArea label="Payment" rows={1} value={draft.paymentText} onChange={(event) => set({ paymentText: event.target.value })} />
      <TextArea label="Monthly services. {notice} is your notice in days." rows={1} value={draft.contractText} onChange={(event) => set({ contractText: event.target.value })} />
      <Button onClick={() => onSave(draft)}>Save my terms</Button>
      <div className="text-sm">
        <p className="font-semibold">As they print on every sales order:</p>
        {printed.map((line) => (
          <p key={line} className={line.includes("not set]") ? "text-coral" : ""}>
            {line}
          </p>
        ))}
      </div>
    </section>
  );
}

/** The next date the contract bills on, from today (YYYY-MM-DD). */
export function nextBillDay(today: string, billDay: number): string {
  const [year, month, day] = today.split("-").map(Number);
  const pad = (n: number) => String(n).padStart(2, "0");
  if (!year || billDay < 1 || billDay > 28) return "";
  if (billDay >= day) return `${year}-${pad(month)}-${pad(billDay)}`;
  return month === 12 ? `${year + 1}-01-${pad(billDay)}` : `${year}-${pad(month + 1)}-${pad(billDay)}`;
}

const blank = (today: string): Contract => ({ id: null, customer: "", business: "", service: "", monthly: 0, billDay: 1, startOn: today, noticeDays: null, cancelFeePct: null, cancelRequestedOn: "", endsOn: "", notes: "" });

export function ContractForm({ contract, businesses, onSave, onCancel }: { contract: Contract; businesses: string[]; onSave: (contract: Contract) => void; onCancel: () => void }) {
  const [draft, setDraft] = useState(contract);
  const [monthly, setMonthly] = useState(contract.monthly ? String(contract.monthly) : "");
  const [notice, setNotice] = useState(contract.noticeDays === null ? "" : String(contract.noticeDays));
  const [fee, setFee] = useState(contract.cancelFeePct === null ? "" : String(contract.cancelFeePct));
  return (
    <section className="flex flex-col gap-3 rounded border border-slate/30 bg-white p-4" aria-label="Service contract">
      <div className="grid gap-2 md:grid-cols-3">
        <TextInput label="Customer" value={draft.customer} onChange={(event) => setDraft({ ...draft, customer: event.target.value })} />
        <Select label="Business" value={draft.business} onChange={(event) => setDraft({ ...draft, business: event.target.value })}>
          <option value="">Pick one</option>
          {businesses.map((name) => (
            <option key={name}>{name}</option>
          ))}
        </Select>
        <TextInput label="Service" value={draft.service} onChange={(event) => setDraft({ ...draft, service: event.target.value })} />
        <TextInput label="Monthly amount" value={monthly} onChange={(event) => setMonthly(event.target.value)} />
        <TextInput label="Billing day (1 to 28)" value={String(draft.billDay)} onChange={(event) => setDraft({ ...draft, billDay: Number(event.target.value) || 0 })} />
        <TextInput label="Started (YYYY-MM-DD)" value={draft.startOn} onChange={(event) => setDraft({ ...draft, startOn: event.target.value })} />
        <TextInput label="Notice in days (empty for your default)" value={notice} onChange={(event) => setNotice(event.target.value)} />
        <TextInput label="Fee to end it, % of a month (empty for your default)" value={fee} onChange={(event) => setFee(event.target.value)} />
        <TextInput label="Notes" value={draft.notes} onChange={(event) => setDraft({ ...draft, notes: event.target.value })} />
      </div>
      <div className="flex gap-2">
        <Button
          onClick={() =>
            onSave({ ...draft, monthly: Number(monthly) || 0, noticeDays: notice.trim() === "" ? null : Number(notice), cancelFeePct: fee.trim() === "" ? null : Number(fee) })
          }
        >
          Save contract
        </Button>
        <Button variant="secondary" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </section>
  );
}

export function Rules() {
  const [board, setBoard] = useState<RulesBoard | null>(null);
  const [open, setOpen] = useState<Contract | null>(null);
  const [message, setMessage] = useState("");
  const [billing, setBilling] = useState<{ id: number; invoiceNumber: string } | null>(null);
  const [error, setError] = useState("");
  const fail = (reason: unknown) => setError(String(reason));
  const call = (name: string, input: Record<string, unknown> = {}) => extCall<RulesBoard>(name, { today: localDay(), ...input });
  const show = (next: RulesBoard) => {
    setBoard(next);
    setOpen(null);
    setError("");
  };
  useEffect(() => {
    call("ext.spend.rules").then(setBoard).catch(fail);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const due = board?.toBill.length ?? 0;
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone={due > 0 ? "warn" : "ok"}
        status={board ? `${board.contracts.length} service contracts. ${due} to bill this month.` : "Reading your terms and contracts."}
        todo="Set your restocking fee and contract notice once. Add each monthly service contract."
        then="Your terms print on every sales order. Contracts to bill show in your Morning Brief."
      />
      {error && <p className="text-coral">{error}</p>}
      {message && <p>{message}</p>}
      {board && <TermsForm key={JSON.stringify(board.terms)} terms={board.terms} printed={board.printed} onSave={(terms) => call("ext.spend.terms_save", { terms }).then(show).catch(fail)} />}
      <section className="flex flex-col gap-2" aria-label="Service contracts">
        <div className="flex items-center gap-3">
          <h2 className="text-lg font-semibold text-navy">Monthly service contracts</h2>
          <Button variant="secondary" onClick={() => setOpen(blank(board?.today ?? localDay()))}>
            Add a contract
          </Button>
        </div>
        {open && board && <ContractForm contract={open} businesses={board.businesses} onSave={(contract) => call("ext.spend.contract_save", { contract }).then(show).catch(fail)} onCancel={() => setOpen(null)} />}
        <table className="text-sm">
          <thead>
            <tr className="text-left text-slate">
              {["Customer", "Service", "Monthly", "Bills on day", "Last billed", "Ends", ""].map((name) => (
                <th key={name} className="px-2">
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {board?.contracts.map((row) => {
              const billNow = row.id !== null && board.toBill.includes(row.id);
              return (
                <tr key={row.id} className="border-t border-slate/20">
                  <td className="px-2 py-1">{row.customer}</td>
                  <td className="px-2 py-1">{row.service}</td>
                  <td className="px-2 py-1">{money(row.monthly)}</td>
                  <td className="px-2 py-1">{row.billDay}</td>
                  <td className="px-2 py-1">{row.lastBilled}</td>
                  <td className="px-2 py-1">{row.endsOn ? `${row.endsOn} (asked ${row.cancelRequestedOn})` : ""}</td>
                  <td className="flex gap-2 px-2 py-1">
                    {billNow && billing?.id !== row.id && (
                      <button type="button" className="font-semibold text-coral underline" onClick={() => setBilling({ id: row.id as number, invoiceNumber: "" })}>
                        Bill this month
                      </button>
                    )}
                    {billing?.id === row.id && (
                      <span className="flex items-end gap-1">
                        <TextInput label="Invoice number (optional)" value={billing.invoiceNumber} onChange={(event) => setBilling({ ...billing, invoiceNumber: event.target.value })} />
                        <Button
                          variant="secondary"
                          onClick={() =>
                            call("ext.spend.contract_billed", { id: row.id, invoiceNumber: billing.invoiceNumber })
                              .then((next) => {
                                show(next);
                                setBilling(null);
                              })
                              .catch(fail)
                          }
                        >
                          Mark billed
                        </Button>
                      </span>
                    )}
                    {!row.endsOn && (
                      <button
                        type="button"
                        className="text-slate underline"
                        onClick={() =>
                          call("ext.spend.contract_cancel", { id: row.id, requestedOn: board.today })
                            .then((next) => {
                              show(next);
                              if (next.cancellation) setMessage(`${row.customer} ends ${next.cancellation.endsOn}. ${next.cancellation.monthsLeftToBill} more month(s) to bill. Fee to end: ${money(next.cancellation.fee)}.`);
                            })
                            .catch(fail)
                        }
                      >
                        Customer cancels today
                      </button>
                    )}
                    {!row.endsOn && <AddToCalendar title={`Bill ${row.customer}: ${row.service}`} date={nextBillDay(board.today, row.billDay)} details={`Monthly ${money(row.monthly)}`} />}
                    <button type="button" className="text-slate underline" onClick={() => setOpen(row)}>
                      Edit
                    </button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </section>
    </div>
  );
}
