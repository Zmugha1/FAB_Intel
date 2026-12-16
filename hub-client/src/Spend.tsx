import { useEffect, useState } from "react";
import { Button, PageSummary, Select, TextInput, extCall, money } from "../.hub/crates/hub-app/src/kit";
import { localDay } from "./Production";

// Expenses and payments owed. Business receipts with the photo read on this computer, the ones she
// paid personally until she is paid back, and one-time payments the business owes. Owner only.

export type Expense = {
  id: number | null;
  spentOn: string;
  place: string;
  amount: number;
  category: string;
  business: string;
  metWith: string;
  purpose: string;
  paidPersonally: boolean;
  repaidOn: string;
  hasReceipt?: boolean;
};
export type Payable = { id: number | null; payee: string; what: string; amount: number; dueOn: string; paidOn: string; note: string };
export type SpendBoard = {
  expenses: Expense[];
  payables: Payable[];
  totals: { spent: number; toRepay: number; owed: number; overdue: number };
  categories: string[];
  businesses: string[];
  today: string;
};

const blankExpense = (today: string): Expense => ({ id: null, spentOn: today, place: "", amount: 0, category: "", business: "", metWith: "", purpose: "", paidPersonally: false, repaidOn: "" });
const blankPayable: Payable = { id: null, payee: "", what: "", amount: 0, dueOn: "", paidOn: "", note: "" };

export function ExpenseForm({ expense, categories, businesses, onSave, onRead, onCancel }: {
  expense: Expense;
  categories: string[];
  businesses: string[];
  onSave: (expense: Expense, photo: File | null) => void;
  onRead: (photo: File) => Promise<Partial<Expense>>;
  onCancel: () => void;
}) {
  const [draft, setDraft] = useState(expense);
  const [amount, setAmount] = useState(expense.amount ? String(expense.amount) : "");
  const [photo, setPhoto] = useState<File | null>(null);
  const [reading, setReading] = useState("");
  const set = (patch: Partial<Expense>) => setDraft({ ...draft, ...patch });
  const read = async (file: File | undefined) => {
    if (!file) return;
    setPhoto(file);
    setReading("Reading the receipt on this computer...");
    try {
      const found = await onRead(file);
      setDraft((current) => ({ ...current, ...Object.fromEntries(Object.entries(found).filter(([, value]) => value)) }));
      if (found.amount) setAmount(String(found.amount));
      setReading("Read on this computer. Check it before you save.");
    } catch (reason) {
      setReading(String(reason));
    }
  };
  return (
    <section className="flex flex-col gap-3 rounded border border-slate/30 bg-white p-4" aria-label="Expense">
      <label className="flex flex-col gap-1">
        Receipt photo (read on this computer, nothing leaves)
        <input type="file" accept="image/jpeg,image/png" onChange={(event) => read(event.target.files?.[0])} />
      </label>
      {reading && <p className="text-sm text-slate">{reading}</p>}
      <div className="grid gap-2 md:grid-cols-3">
        <TextInput label="Date" value={draft.spentOn} onChange={(event) => set({ spentOn: event.target.value })} />
        <TextInput label="Place" value={draft.place} onChange={(event) => set({ place: event.target.value })} />
        <TextInput label="Amount" value={amount} onChange={(event) => setAmount(event.target.value)} />
        <Select label="Category" value={draft.category} onChange={(event) => set({ category: event.target.value })}>
          <option value="">Pick one</option>
          {categories.map((name) => (
            <option key={name}>{name}</option>
          ))}
        </Select>
        <Select label="For which business" value={draft.business} onChange={(event) => set({ business: event.target.value })}>
          <option value="">Pick one</option>
          {businesses.map((name) => (
            <option key={name}>{name}</option>
          ))}
        </Select>
        <TextInput label="Met with" value={draft.metWith} onChange={(event) => set({ metWith: event.target.value })} />
        <TextInput label="What it was for" value={draft.purpose} onChange={(event) => set({ purpose: event.target.value })} />
        <TextInput label="Paid back on (YYYY-MM-DD)" value={draft.repaidOn} onChange={(event) => set({ repaidOn: event.target.value })} />
      </div>
      <label className="flex items-center gap-2">
        <input type="checkbox" checked={draft.paidPersonally} onChange={(event) => set({ paidPersonally: event.target.checked })} />
        I paid this personally and the business owes it back
      </label>
      <div className="flex gap-2">
        <Button onClick={() => onSave({ ...draft, amount: Number(amount) || 0 }, photo)}>Save expense</Button>
        <Button variant="secondary" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </section>
  );
}

export function PayableForm({ payable, onSave, onCancel }: { payable: Payable; onSave: (payable: Payable) => void; onCancel: () => void }) {
  const [draft, setDraft] = useState(payable);
  const [amount, setAmount] = useState(payable.amount ? String(payable.amount) : "");
  return (
    <section className="flex flex-col gap-3 rounded border border-slate/30 bg-white p-4" aria-label="Payment owed">
      <div className="grid gap-2 md:grid-cols-3">
        <TextInput label="Owed to" value={draft.payee} onChange={(event) => setDraft({ ...draft, payee: event.target.value })} />
        <TextInput label="For" value={draft.what} onChange={(event) => setDraft({ ...draft, what: event.target.value })} />
        <TextInput label="Amount owed" value={amount} onChange={(event) => setAmount(event.target.value)} />
        <TextInput label="Due (YYYY-MM-DD)" value={draft.dueOn} onChange={(event) => setDraft({ ...draft, dueOn: event.target.value })} />
        <TextInput label="Paid on (YYYY-MM-DD)" value={draft.paidOn} onChange={(event) => setDraft({ ...draft, paidOn: event.target.value })} />
        <TextInput label="Note" value={draft.note} onChange={(event) => setDraft({ ...draft, note: event.target.value })} />
      </div>
      <div className="flex gap-2">
        <Button onClick={() => onSave({ ...draft, amount: Number(amount) || 0 })}>Save payment owed</Button>
        <Button variant="secondary" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </section>
  );
}

function saveBytes(out: { fileName: string; mime: string; bytes: number[] }) {
  const url = URL.createObjectURL(new Blob([new Uint8Array(out.bytes)], { type: out.mime }));
  const link = document.createElement("a");
  link.href = url;
  link.download = out.fileName;
  link.click();
  URL.revokeObjectURL(url);
}

const bytesOf = async (file: File) => Array.from(new Uint8Array(await file.arrayBuffer()));

export function Spend() {
  const [board, setBoard] = useState<SpendBoard | null>(null);
  const [month, setMonth] = useState(localDay().slice(0, 7));
  const [expense, setExpense] = useState<Expense | null>(null);
  const [payable, setPayable] = useState<Payable | null>(null);
  const [error, setError] = useState("");
  const fail = (reason: unknown) => setError(String(reason));
  const show = (next: SpendBoard) => {
    setBoard(next);
    setExpense(null);
    setPayable(null);
    setError("");
  };
  const call = (name: string, input: Record<string, unknown> = {}) => extCall<SpendBoard>(name, { month, today: localDay(), ...input });
  useEffect(() => {
    call("ext.spend.board").then(setBoard).catch(fail);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [month]);
  const totals = board?.totals;
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone={totals && totals.overdue > 0 ? "warn" : "ok"}
        status={totals ? `${money(totals.spent)} spent this month. ${money(totals.toRepay)} to pay you back. ${money(totals.owed)} owed, ${money(totals.overdue)} overdue.` : "Reading your expenses."}
        todo="Snap each receipt and save it. Add one-time payments the business owes with their due dates."
        then="Receipts are read by the local model on this computer. Payments due this week show in your Morning Brief."
      />
      {error && <p className="text-coral">{error}</p>}
      <div className="flex flex-wrap items-end gap-3">
        <TextInput label="Month (YYYY-MM, empty for all)" value={month} onChange={(event) => setMonth(event.target.value)} />
        <Button onClick={() => setExpense(blankExpense(board?.today ?? localDay()))}>Add an expense</Button>
        <Button variant="secondary" onClick={() => setPayable(blankPayable)}>
          Add a payment owed
        </Button>
        <Button variant="secondary" onClick={() => extCall<{ fileName: string; mime: string; bytes: number[] }>("ext.spend.export", { month }).then(saveBytes).catch(fail)}>
          Export to Excel
        </Button>
      </div>
      {expense && board && (
        <ExpenseForm
          expense={expense}
          categories={board.categories}
          businesses={board.businesses}
          onRead={async (photo) => (await extCall<{ draft: Partial<Expense> }>("ext.spend.receipt_read", { bytes: await bytesOf(photo) })).draft}
          onSave={async (next, photo) => {
            try {
              show(await call("ext.spend.expense_save", { expense: next, receiptMime: photo?.type ?? "", receipt: photo ? await bytesOf(photo) : [] }));
            } catch (reason) {
              fail(reason);
            }
          }}
          onCancel={() => setExpense(null)}
        />
      )}
      {payable && <PayableForm payable={payable} onSave={(next) => call("ext.spend.payable_save", { payable: next }).then(show).catch(fail)} onCancel={() => setPayable(null)} />}
      <section className="flex flex-col gap-2" aria-label="Payments owed">
        <h2 className="text-lg font-semibold text-navy">Payments owed</h2>
        <table className="text-sm">
          <thead>
            <tr className="text-left text-slate">
              <th className="px-2">Owed to</th>
              <th className="px-2">For</th>
              <th className="px-2">Amount</th>
              <th className="px-2">Due</th>
              <th className="px-2">Paid</th>
              <th className="px-2" />
            </tr>
          </thead>
          <tbody>
            {board?.payables.map((row) => {
              const overdue = !row.paidOn && row.dueOn !== "" && row.dueOn < (board?.today ?? "");
              return (
                <tr key={row.id} className="border-t border-slate/20">
                  <td className="px-2 py-1">{row.payee}</td>
                  <td className="px-2 py-1">{row.what}</td>
                  <td className="px-2 py-1">{money(row.amount)}</td>
                  <td className={`px-2 py-1 ${overdue ? "font-semibold text-coral" : ""}`}>{row.dueOn}{overdue ? ", overdue" : ""}</td>
                  <td className="px-2 py-1">{row.paidOn}</td>
                  <td className="px-2 py-1">
                    {!row.paidOn && (
                      <button type="button" className="text-navy underline" onClick={() => call("ext.spend.payable_save", { payable: { ...row, paidOn: board?.today } }).then(show).catch(fail)}>
                        Mark paid today
                      </button>
                    )}{" "}
                    <button type="button" className="text-slate underline" onClick={() => setPayable(row)}>
                      Edit
                    </button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </section>
      <section className="flex flex-col gap-2" aria-label="Expenses">
        <h2 className="text-lg font-semibold text-navy">Expenses</h2>
        <table className="text-sm">
          <thead>
            <tr className="text-left text-slate">
              {["Date", "Place", "Amount", "Category", "Business", "Met with", "Paid personally", ""].map((name) => (
                <th key={name} className="px-2">
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {board?.expenses.map((row) => (
              <tr key={row.id} className="border-t border-slate/20">
                <td className="px-2 py-1">{row.spentOn}</td>
                <td className="px-2 py-1">{row.place}</td>
                <td className="px-2 py-1">{money(row.amount)}</td>
                <td className="px-2 py-1">{row.category}</td>
                <td className="px-2 py-1">{row.business}</td>
                <td className="px-2 py-1">{row.metWith}</td>
                <td className="px-2 py-1">{row.paidPersonally ? (row.repaidOn ? `Paid back ${row.repaidOn}` : "To pay back") : ""}</td>
                <td className="px-2 py-1">
                  <button type="button" className="text-slate underline" onClick={() => setExpense(row)}>
                    Edit
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
    </div>
  );
}
