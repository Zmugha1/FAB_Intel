import { useEffect, useState } from "react";
import { Button, PageSummary, TextArea, TextInput, extCall } from "../.hub/crates/hub-app/src/kit";

// Vendor directory in the owner's own columns (her Preferred Vendors sheet). Import her sheet once;
// each purchase order starts from a vendor's address, contact lines and terms here.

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
  website: string;
  contact: string;
  products: string;
  usWarehouse: string;
  decorationType: string;
  asiNumber: string;
};
type Board = { vendors: Vendor[]; imported?: number };

const EMPTY: Vendor = {
  name: "", address: "", phone: "", phone2: "", email: "", customerNo: "", shipVia: "", fob: "", shippingTerms: "", payment: "", notes: "",
  website: "", contact: "", products: "", usWarehouse: "", decorationType: "", asiNumber: "",
};

const FIELDS: [keyof Vendor, string][] = [
  ["name", "Vendor"], ["contact", "Contact"], ["phone", "Phone"], ["phone2", "Second phone"], ["email", "Email"], ["website", "Website"],
  ["products", "Products"], ["decorationType", "Decoration type"], ["usWarehouse", "US warehouse"], ["asiNumber", "ASI number"],
  ["customerNo", "Your customer number"], ["shipVia", "Ship via"], ["fob", "FOB"], ["shippingTerms", "Shipping terms"], ["payment", "Payment"],
];

export function VendorForm({ vendor, onSave, onRemove, onCancel }: { vendor: Vendor; onSave: (vendor: Vendor) => void; onRemove?: () => void; onCancel: () => void }) {
  const [draft, setDraft] = useState(vendor);
  return (
    <section className="flex flex-col gap-3 rounded border border-slate/30 bg-white p-4" aria-label="Vendor">
      <div className="grid gap-2 md:grid-cols-3">
        {FIELDS.map(([key, label]) => (
          <TextInput key={key} label={label} value={draft[key]} onChange={(event) => setDraft({ ...draft, [key]: event.target.value })} />
        ))}
      </div>
      <TextArea label="Address, as it prints" rows={2} value={draft.address} onChange={(event) => setDraft({ ...draft, address: event.target.value })} />
      <TextArea label="Notes" rows={2} value={draft.notes} onChange={(event) => setDraft({ ...draft, notes: event.target.value })} />
      <div className="flex gap-2">
        <Button onClick={() => onSave(draft)}>Save vendor</Button>
        <Button variant="secondary" onClick={onCancel}>
          Cancel
        </Button>
        {onRemove && (
          <Button variant="secondary" onClick={onRemove}>
            Remove from the directory
          </Button>
        )}
      </div>
    </section>
  );
}

export function VendorTable({ vendors, onOpen }: { vendors: Vendor[]; onOpen: (vendor: Vendor) => void }) {
  return (
    <div className="overflow-x-auto">
      <table className="min-w-max text-sm">
        <thead>
          <tr className="text-left text-slate">
            {["Vendor", "Contact", "Phone", "Email", "Website", "Products", "Decoration type", "US warehouse", "ASI number"].map((name) => (
              <th key={name} className="px-2 py-1 font-medium">
                {name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {vendors.map((vendor) => (
            <tr key={vendor.name} className="border-t border-slate/20">
              <td className="px-2 py-1">
                <button type="button" className="font-semibold text-navy underline" onClick={() => onOpen(vendor)}>
                  {vendor.name}
                </button>
              </td>
              <td className="px-2 py-1">{vendor.contact}</td>
              <td className="px-2 py-1">{vendor.phone}</td>
              <td className="px-2 py-1">{vendor.email}</td>
              <td className="px-2 py-1">{vendor.website}</td>
              <td className="px-2 py-1">{vendor.products}</td>
              <td className="px-2 py-1">{vendor.decorationType}</td>
              <td className="px-2 py-1">{vendor.usWarehouse}</td>
              <td className="px-2 py-1">{vendor.asiNumber}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function Vendors() {
  const [board, setBoard] = useState<Board | null>(null);
  const [open, setOpen] = useState<{ vendor: Vendor; existing: boolean } | null>(null);
  const [search, setSearch] = useState("");
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const fail = (reason: unknown) => setError(String(reason));
  const show = (next: Board) => {
    setBoard(next);
    setOpen(null);
    setError("");
  };
  useEffect(() => {
    extCall<Board>("ext.orders.vendor_list").then(setBoard).catch(fail);
  }, []);
  const onImport = async (file: File | undefined) => {
    if (!file) return;
    try {
      const next = await extCall<Board>("ext.orders.vendor_import", { bytes: Array.from(new Uint8Array(await file.arrayBuffer())) });
      show(next);
      setMessage(`${next.imported ?? 0} vendors read from ${file.name}.`);
    } catch (reason) {
      fail(reason);
    }
  };
  const term = search.trim().toLowerCase();
  const shown = (board?.vendors ?? []).filter((vendor) => !term || [vendor.name, vendor.products, vendor.decorationType, vendor.contact].some((value) => value.toLowerCase().includes(term)));
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone="ok"
        status={`${board?.vendors.length ?? 0} vendors in your directory.`}
        todo="Import your Preferred Vendors sheet once, then keep each vendor up to date here."
        then="Each purchase order starts from the vendor's address, contact lines and terms."
      />
      <div className="flex flex-wrap items-end gap-3">
        <TextInput label="Find a vendor, product or decoration type" value={search} onChange={(event) => setSearch(event.target.value)} />
        <label className="cursor-pointer rounded border border-navy px-3 py-2 text-navy">
          Import my vendor sheet (Excel or CSV)
          <input type="file" accept=".xlsx,.xls,.csv" className="sr-only" onChange={(event) => onImport(event.target.files?.[0])} />
        </label>
        <Button variant="secondary" onClick={() => setOpen({ vendor: EMPTY, existing: false })}>
          Add a vendor
        </Button>
        {message && <span className="text-sm text-slate">{message}</span>}
      </div>
      {error && <p className="text-coral">{error}</p>}
      {open && (
        <VendorForm
          key={open.vendor.name}
          vendor={open.vendor}
          onSave={(vendor) => extCall<Board>("ext.orders.vendor_edit", { vendor }).then(show).catch(fail)}
          onRemove={open.existing ? () => extCall<Board>("ext.orders.vendor_remove", { name: open.vendor.name }).then(show).catch(fail) : undefined}
          onCancel={() => setOpen(null)}
        />
      )}
      <VendorTable vendors={shown} onOpen={(vendor) => setOpen({ vendor, existing: true })} />
    </div>
  );
}
