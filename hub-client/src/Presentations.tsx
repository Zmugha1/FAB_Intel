// Presentations: products picked for one customer with the price chosen for them. The customer
// copy shows what the customer may see and says it is not a quote.
import { useEffect, useState } from "react";
import { Button, CopyOverlay, Letterhead, PageSummary, Select, TextArea, TextInput, day, extCall, money, type DocBusiness, type DocParty } from "../.hub/crates/hub-app/src/kit";

type CustomerSafe = {
  name: string;
  category: string;
  description: string;
  imprint: string;
  productionDays: number | null;
  shipsFrom: string;
  madeInUsa: boolean;
  safety: string;
  sizes: string[];
  colors: string[];
};
export type PresentationCopy = {
  number: string;
  title: string;
  createdAt: number;
  business: DocBusiness | null;
  customer: DocParty;
  notes: string;
  items: { product: CustomerSafe; qty: number; price: number; note: string }[];
};
type Presentation = { id?: number | null; contactId: number; businessId: number | null; title: string; notes: string; items: { productId: number; qty: number; price: number; note: string }[] };
type Board = {
  presentations: { id: number; number: string; title: string; customer: string; items: number; updatedAt: number }[];
  contacts: { id?: number | null; name: string; company: string }[];
  products: { id: number; name: string }[];
  businesses: { id: number; name: string }[];
};

export function PresentationCopyView({ copy }: { copy: PresentationCopy }) {
  return (
    <article className="print-area flex flex-col gap-4 bg-white p-8 text-ink">
      <Letterhead business={copy.business} kind="Presentation" number={copy.number} date={day(copy.createdAt)} customer={copy.customer} />
      {copy.title && <h1 className="text-2xl">{copy.title}</h1>}
      {copy.notes && <p className="whitespace-pre-wrap">{copy.notes}</p>}
      {copy.items.map((item, index) => (
        <section key={index} className="flex flex-col gap-1 border-b border-slate/20 pb-3">
          <h2 className="text-lg font-semibold">{item.product.name}</h2>
          {item.product.description && <p>{item.product.description}</p>}
          {item.price > 0 && (
            <p className="font-semibold">
              {money(item.price)} each{item.qty > 0 ? ` for ${item.qty}` : ""}
            </p>
          )}
          {item.product.sizes.length > 0 && <p>Sizes: {item.product.sizes.join(", ")}</p>}
          {item.product.colors.length > 0 && <p>Colors: {item.product.colors.join(", ")}</p>}
          {item.product.imprint && <p>Imprint: {item.product.imprint}</p>}
          {item.product.productionDays !== null && <p>Production: {item.product.productionDays} business days</p>}
          {item.product.shipsFrom && <p>Ships from {item.product.shipsFrom}</p>}
          {item.product.madeInUsa && <p>Made in USA</p>}
          {item.product.safety && <p>Safety: {item.product.safety}</p>}
          {item.note && <p>{item.note}</p>}
        </section>
      ))}
      <p className="text-sm">This is a presentation of ideas, not a quote.</p>
    </article>
  );
}

// A customer copy over the page, with Print and Close. Only the copy prints.
export function PresentationForm({
  board,
  presentation,
  error,
  onSave,
  onBack,
}: {
  board: Board;
  presentation: Presentation;
  error: string;
  onSave: (presentation: Presentation) => void;
  onBack: () => void;
}) {
  const [form, setForm] = useState<Presentation>(presentation);
  const set = (patch: Partial<Presentation>) => setForm({ ...form, ...patch });
  const setItem = (index: number, patch: Partial<Presentation["items"][number]>) =>
    set({ items: form.items.map((item, at) => (at === index ? { ...item, ...patch } : item)) });
  return (
    <section className="flex max-w-4xl flex-col gap-3">
      <h1 className="text-2xl">{presentation.id ? form.title || "Presentation" : "New presentation"}</h1>
      <Select label="Customer" value={String(form.contactId || "")} onChange={(event) => set({ contactId: Number(event.target.value) })}>
        <option value="">Pick a customer</option>
        {board.contacts.map((contact) => (
          <option key={contact.id ?? contact.name} value={String(contact.id)}>
            {contact.company ? `${contact.name}, ${contact.company}` : contact.name}
          </option>
        ))}
      </Select>
      {board.businesses.length > 0 && (
        <Select label="Business" value={String(form.businessId ?? "")} onChange={(event) => set({ businessId: event.target.value ? Number(event.target.value) : null })}>
          <option value="">Pick the business</option>
          {board.businesses.map((business) => (
            <option key={business.id} value={String(business.id)}>
              {business.name}
            </option>
          ))}
        </Select>
      )}
      <TextInput label="Title" value={form.title} onChange={(event) => set({ title: event.target.value })} />
      <TextArea label="Note to the customer" value={form.notes} onChange={(event) => set({ notes: event.target.value })} />
      {form.items.map((item, index) => (
        <div key={index} className="flex flex-wrap items-end gap-2 rounded border border-slate/30 p-2">
          <Select label="Product" value={String(item.productId || "")} onChange={(event) => setItem(index, { productId: Number(event.target.value) })}>
            <option value="">Pick a product</option>
            {board.products.map((product) => (
              <option key={product.id} value={String(product.id)}>
                {product.name}
              </option>
            ))}
          </Select>
          <TextInput label="Quantity shown" value={String(item.qty)} onChange={(event) => setItem(index, { qty: Number(event.target.value) || 0 })} />
          <TextInput label="Price each shown" value={String(item.price)} onChange={(event) => setItem(index, { price: Number(event.target.value) || 0 })} />
          <TextInput label="Note" value={item.note} onChange={(event) => setItem(index, { note: event.target.value })} />
          <button type="button" className="text-sm text-slate underline" onClick={() => set({ items: form.items.filter((_, at) => at !== index) })}>
            Remove
          </button>
        </div>
      ))}
      <div>
        <Button variant="secondary" onClick={() => set({ items: [...form.items, { productId: 0, qty: 0, price: 0, note: "" }] })}>
          Add a product
        </Button>
      </div>
      <p className="text-sm text-slate">The customer sees the product's description, sizes, colors, imprint, production time and where it ships from. Never the supplier or your cost.</p>
      {error && <p className="text-coral">{error}</p>}
      <div className="flex gap-2">
        <Button onClick={() => onSave(form)}>Save presentation</Button>
        <Button variant="secondary" onClick={onBack}>
          Back to presentations
        </Button>
      </div>
    </section>
  );
}

export function Presentations() {
  const [board, setBoard] = useState<Board | null>(null);
  const [editing, setEditing] = useState<Presentation | null>(null);
  const [copy, setCopy] = useState<PresentationCopy | null>(null);
  const [error, setError] = useState("");
  const fail = (value: unknown) => setError(typeof value === "string" ? value : "That did not work.");

  function load() {
    extCall<Board>("ext.presentations.board").then(setBoard).catch(fail);
  }
  useEffect(load, []);

  if (editing && board) {
    return (
      <PresentationForm
        key={editing.id ?? "new"}
        board={board}
        presentation={editing}
        error={error}
        onSave={(value) => {
          setError("");
          extCall<Presentation>("ext.presentations.save", { presentation: value })
            .then((saved) => {
              setEditing(null);
              load();
              return extCall<PresentationCopy>("ext.presentations.copy", { id: saved.id }).then(setCopy);
            })
            .catch(fail);
        }}
        onBack={() => {
          setEditing(null);
          setError("");
        }}
      />
    );
  }
  const rows = board?.presentations ?? [];
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone="ok"
        status={rows.length === 1 ? "1 presentation." : `${rows.length} presentations.`}
        todo="Pick products for a customer and choose the price to show."
        then="The customer copy shows what they may see. It is not a quote."
      >
        <Button onClick={() => setEditing({ contactId: 0, businessId: null, title: "", notes: "", items: [] })}>New presentation</Button>
      </PageSummary>
      {error && <p className="text-coral">{error}</p>}
      {rows.length === 0 ? (
        <p>No presentations yet.</p>
      ) : (
        <table className="w-full text-left">
          <thead>
            <tr>
              <th>Number</th>
              <th>Title</th>
              <th>Customer</th>
              <th>Products</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <tr key={row.id} className="border-t border-slate/20">
                <td>{row.number}</td>
                <td>{row.title}</td>
                <td>{row.customer}</td>
                <td>{row.items}</td>
                <td className="flex gap-3">
                  <button type="button" className="text-navy underline" onClick={() => extCall<Presentation>("ext.presentations.get", { id: row.id }).then(setEditing).catch(fail)}>
                    Edit
                  </button>
                  <button type="button" className="text-navy underline" onClick={() => extCall<PresentationCopy>("ext.presentations.copy", { id: row.id }).then(setCopy).catch(fail)}>
                    Customer copy
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {copy && (
        <CopyOverlay onClose={() => setCopy(null)}>
          <PresentationCopyView copy={copy} />
        </CopyOverlay>
      )}
    </div>
  );
}
