import { useEffect, useState } from "react";
import { Button, TextInput, extCall, money } from "../.hub/crates/hub-app/src/kit";

// Her past purchase orders from her Google PO sheet, downloaded as Excel and imported here, or
// imported from a synced folder on Connections. History only: live POs are made from invoices.

export type PastPo = { number: string; date: string; vendor: string; customer: string; description: string; quantity: string; amount: number; status: string; inHands: string };

export function PastPoTable({ rows }: { rows: PastPo[] }) {
  if (rows.length === 0) return <p className="text-sm text-slate">No past purchase orders imported yet.</p>;
  return (
    <div className="overflow-x-auto">
      <table className="min-w-max text-sm">
        <thead>
          <tr className="text-left text-slate">
            {["PO", "Date", "Vendor", "Customer", "Items", "Qty", "Total", "Status", "In hands"].map((name) => (
              <th key={name} className="px-2 py-1 font-medium">
                {name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, n) => (
            <tr key={`${row.number}-${n}`} className="border-t border-slate/20">
              <td className="px-2 py-1">{row.number}</td>
              <td className="px-2 py-1">{row.date}</td>
              <td className="px-2 py-1">{row.vendor}</td>
              <td className="px-2 py-1">{row.customer}</td>
              <td className="px-2 py-1">{row.description}</td>
              <td className="px-2 py-1">{row.quantity}</td>
              <td className="px-2 py-1">{row.amount ? money(row.amount) : ""}</td>
              <td className="px-2 py-1">{row.status}</td>
              <td className="px-2 py-1">{row.inHands}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function PastPos() {
  const [rows, setRows] = useState<PastPo[]>([]);
  const [search, setSearch] = useState("");
  const [message, setMessage] = useState("");
  const load = () =>
    extCall<{ history: PastPo[] }>("ext.orders.po_history", { search })
      .then((r) => setRows(r.history))
      .catch((reason) => setMessage(String(reason)));
  useEffect(() => {
    void load();
  }, []);
  const onImport = async (file: File | undefined) => {
    if (!file) return;
    try {
      const next = await extCall<{ history: PastPo[]; imported: number }>("ext.orders.po_import", { bytes: Array.from(new Uint8Array(await file.arrayBuffer())) });
      setRows(next.history);
      setMessage(`${next.imported} past purchase orders read from ${file.name}.`);
    } catch (reason) {
      setMessage(String(reason));
    }
  };
  return (
    <section className="flex flex-col gap-2">
      <h2 className="text-lg font-semibold text-navy">Past purchase orders</h2>
      <div className="flex flex-wrap items-end gap-2">
        <label className="cursor-pointer rounded border border-navy px-3 py-2 text-navy">
          Import your PO sheet (download it from Google Sheets as Excel)
          <input type="file" accept=".xlsx,.xls,.csv" className="sr-only" onChange={(event) => onImport(event.target.files?.[0])} />
        </label>
        <TextInput label="Search past POs" value={search} onChange={(e) => setSearch(e.target.value)} onKeyDown={(e) => e.key === "Enter" && void load()} />
        <Button variant="secondary" onClick={() => void load()}>
          Search
        </Button>
      </div>
      {message && <p className="text-sm text-slate">{message}</p>}
      <PastPoTable rows={rows} />
    </section>
  );
}
