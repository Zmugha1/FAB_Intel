import { useEffect, useState } from "react";
import { Button, PageSummary, Select, TextInput, extCall, money, openPage } from "../.hub/crates/hub-app/src/kit";
import { invoke } from "../.hub/crates/hub-app/src/ipc";

// Import from the owner's old systems with her own OpenAI account. Her key is saved encrypted on
// this machine. A quote becomes a draft quote, a vendor's purchase order fills the vendor
// directory. Names, emails, phones and addresses are hidden before the text leaves; she sees
// exactly what was sent.

export type RouteTask = { task: string; page: string; dataClass: string; route: "local" | "openAiRedacted" | "openAiPicture" | "code"; leavesComputer: string };
export type ImportSettings = {
  keyStored: boolean;
  keyPrefix: string | null;
  model: string;
  defaultModel: string;
  imageModel?: string;
  localModel?: string;
  visionModel?: string;
  routes?: RouteTask[];
};

const ROUTE_LABEL: Record<RouteTask["route"], string> = {
  local: "Local model on this computer",
  openAiRedacted: "Your OpenAI account, names hidden",
  openAiPicture: "Your OpenAI account, picture from a description",
  code: "No AI: your rules in code",
};

/** Where each AI task runs, by the data it touches. */
export function RoutesTable({ routes }: { routes: RouteTask[] }) {
  return (
    <section className="flex flex-col gap-2" aria-label="Where each task runs">
      <h2 className="text-lg font-semibold text-navy">Where each task runs</h2>
      <table className="text-sm">
        <thead>
          <tr className="text-left text-slate">
            <th className="px-2">Task</th>
            <th className="px-2">Page</th>
            <th className="px-2">Data</th>
            <th className="px-2">Runs on</th>
            <th className="px-2">What leaves this computer</th>
          </tr>
        </thead>
        <tbody>
          {routes.map((row) => (
            <tr key={row.task} className="border-t border-slate/20 align-top">
              <td className="px-2 py-1">{row.task}</td>
              <td className="px-2 py-1">{row.page}</td>
              <td className="px-2 py-1">{row.dataClass}</td>
              <td className="px-2 py-1 font-semibold">{ROUTE_LABEL[row.route]}</td>
              <td className="px-2 py-1">{row.leavesComputer}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
export type DraftLine = { label: string; description: string; qty: number; unitPrice: number; optional: boolean };
export type DraftQuote = {
  title: string;
  customerName: string;
  customerCompany: string;
  customerEmail: string;
  number: string;
  issued: string;
  lines: DraftLine[];
  taxLabel: string;
  subtotal: number;
  tax: number;
  total: number;
};
export type DraftVendor = {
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
};
type ReadQuote = { kind: "quote"; draft: DraftQuote; sent: string; replaced: number; local?: boolean };
type ReadVendor = { kind: "vendor"; draft: DraftVendor; sent: string; replaced: number };
type Contact = { id: number; name: string; company: string };

/** Her OpenAI key and model. The key is never shown again, only its first characters. */
export function KeySettings({ settings, onSave, onRemove, onModel }: { settings: ImportSettings; onSave: (key: string) => void; onRemove: () => void; onModel: (model: string, which?: string) => void }) {
  const [key, setKey] = useState("");
  const [model, setModel] = useState(settings.model);
  const [models, setModels] = useState({ image: settings.imageModel ?? "", local: settings.localModel ?? "", vision: settings.visionModel ?? "" });
  return (
    <section className="flex flex-col gap-3 rounded border border-slate/30 bg-white p-4" aria-label="Your OpenAI account">
      <h2 className="text-lg font-semibold text-navy">Your OpenAI account</h2>
      <p>{settings.keyStored ? `A key is saved on this computer (${settings.keyPrefix}...).` : "No key is saved yet. Make one in your own OpenAI account and paste it here."}</p>
      <div className="flex flex-wrap items-end gap-2">
        <TextInput label="OpenAI key" type="password" autoComplete="off" value={key} onChange={(event) => setKey(event.target.value)} />
        <Button
          onClick={() => {
            onSave(key);
            setKey("");
          }}
        >
          Save key
        </Button>
        {settings.keyStored && (
          <Button variant="secondary" onClick={onRemove}>
            Remove key
          </Button>
        )}
      </div>
      <div className="flex flex-wrap items-end gap-2">
        <TextInput label={`Model (starts as ${settings.defaultModel})`} value={model} onChange={(event) => setModel(event.target.value)} />
        <Button variant="secondary" onClick={() => onModel(model)}>
          Save model
        </Button>
      </div>
      {settings.imageModel !== undefined && (
        <div className="grid gap-2 md:grid-cols-3">
          {([
            ["image", "Picture model (OpenAI)"],
            ["local", "Local text model (Ollama)"],
            ["vision", "Local photo model (Ollama)"],
          ] as const).map(([which, label]) => (
            <div key={which} className="flex items-end gap-2">
              <TextInput label={label} value={models[which]} onChange={(event) => setModels({ ...models, [which]: event.target.value })} />
              <Button variant="secondary" onClick={() => onModel(models[which], which)}>
                Save
              </Button>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

function Sent({ sent, replaced }: { sent: string; replaced: number }) {
  return (
    <details className="rounded border border-slate/30 bg-white p-3 text-sm">
      <summary className="cursor-pointer">What was sent to OpenAI ({replaced} values hidden)</summary>
      <pre className="mt-2 whitespace-pre-wrap">{sent}</pre>
    </details>
  );
}

/** A read quote to check, then a draft quote in the Hub for the contact she picks. */
export function QuotePreview({ read, contacts, onCreate }: { read: ReadQuote; contacts: Contact[]; onCreate: (contactId: number | "new", draft: DraftQuote) => void }) {
  const [draft, setDraft] = useState(read.draft);
  const who = [draft.customerCompany, draft.customerName].filter(Boolean).join(", ");
  const match = contacts.find((contact) => [contact.company, contact.name].some((value) => value && who.toLowerCase().includes(value.toLowerCase())));
  const [contact, setContact] = useState(match ? String(match.id) : "new");
  const counted = draft.lines.filter((line) => !line.optional).reduce((sum, line) => sum + line.qty * line.unitPrice, 0);
  return (
    <section className="flex flex-col gap-3" aria-label="Quote read">
      <h2 className="text-lg font-semibold text-navy">
        Quote {draft.number} for {who || "a customer"}
      </h2>
      <TextInput label="Quote title" value={draft.title} onChange={(event) => setDraft({ ...draft, title: event.target.value })} />
      <table className="text-sm">
        <thead>
          <tr className="text-left text-slate">
            <th className="px-2">Item</th>
            <th className="px-2">Qty</th>
            <th className="px-2">Price</th>
            <th className="px-2">Total</th>
            <th className="px-2">Option</th>
          </tr>
        </thead>
        <tbody>
          {draft.lines.map((line, index) => (
            <tr key={index} className="border-t border-slate/20 align-top">
              <td className="px-2 py-1">
                <p className="font-semibold">{line.label}</p>
                <p className="whitespace-pre-line text-slate">{line.description}</p>
              </td>
              <td className="px-2 py-1">{line.qty}</td>
              <td className="px-2 py-1">{money(line.unitPrice)}</td>
              <td className="px-2 py-1">{money(line.qty * line.unitPrice)}</td>
              <td className="px-2 py-1">{line.optional ? "Yes" : ""}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className={Math.abs(counted - draft.subtotal) > 0.01 && draft.subtotal > 0 ? "text-coral" : ""}>
        Lines add to {money(counted)}. The quote shows a subtotal of {money(draft.subtotal)}
        {draft.taxLabel ? `, tax ${draft.taxLabel} ${money(draft.tax)}` : ""}, total {money(draft.total)}.
      </p>
      <Select label="Contact" value={contact} onChange={(event) => setContact(event.target.value)}>
        <option value="new">Add {who || "the customer"} as a new contact</option>
        {contacts.map((row) => (
          <option key={row.id} value={row.id}>
            {[row.company, row.name].filter(Boolean).join(", ")}
          </option>
        ))}
      </Select>
      <Button onClick={() => onCreate(contact === "new" ? "new" : Number(contact), draft)}>Create the draft quote</Button>
      <p className="text-sm text-slate">Costs come in at zero. Add them on the quote before it goes for approval.</p>
      {read.local ? <p className="text-sm text-slate">Read by the local model on this computer. Nothing was sent anywhere.</p> : <Sent sent={read.sent} replaced={read.replaced} />}
    </section>
  );
}

const VENDOR_FIELDS: [keyof DraftVendor, string][] = [
  ["name", "Vendor"], ["address", "Address"], ["phone", "Phone"], ["phone2", "Second phone"], ["email", "Email"], ["customerNo", "Your customer number"],
  ["shipVia", "Ship via"], ["fob", "FOB"], ["shippingTerms", "Shipping terms"], ["payment", "Payment"],
];

export function VendorPreview({ read, onKeep }: { read: ReadVendor; onKeep: (vendor: DraftVendor) => void }) {
  const [vendor, setVendor] = useState(read.draft);
  return (
    <section className="flex flex-col gap-3" aria-label="Vendor read">
      <h2 className="text-lg font-semibold text-navy">Vendor from the document</h2>
      <div className="grid gap-2 md:grid-cols-2">
        {VENDOR_FIELDS.map(([key, label]) => (
          <TextInput key={key} label={label} value={vendor[key]} onChange={(event) => setVendor({ ...vendor, [key]: event.target.value })} />
        ))}
      </div>
      <Button onClick={() => onKeep(vendor)}>Save to my vendors</Button>
      <Sent sent={read.sent} replaced={read.replaced} />
    </section>
  );
}

export function Import() {
  const [settings, setSettings] = useState<ImportSettings | null>(null);
  const [kind, setKind] = useState<"quote" | "vendor" | "notes">("quote");
  const [read, setRead] = useState<ReadQuote | ReadVendor | null>(null);
  const [contacts, setContacts] = useState<Contact[]>([]);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const fail = (reason: unknown) => {
    setBusy(false);
    setError(String(reason));
  };
  useEffect(() => {
    extCall<ImportSettings>("ext.import.settings").then(setSettings).catch(fail);
    invoke<{ rows: Contact[] }>("customers_board", { stage: null, listName: null, search: null })
      .then((board) => setContacts(board.rows))
      .catch(() => setContacts([]));
  }, []);
  const onFile = async (file: File | undefined) => {
    if (!file) return;
    setError("");
    setMessage("");
    setRead(null);
    setBusy(true);
    try {
      const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
      setRead(await extCall<ReadQuote | ReadVendor>("ext.import.read", { kind, fileName: file.name, bytes }));
      setBusy(false);
    } catch (reason) {
      fail(reason);
    }
  };
  const onCreate = async (contactId: number | "new", draft: DraftQuote) => {
    try {
      let id = contactId;
      if (id === "new") {
        const made = await invoke<{ customer: { id: number } }>("customer_save", {
          customer: { name: draft.customerName || draft.customerCompany, company: draft.customerCompany, email: draft.customerEmail, notes: `Imported with quote ${draft.number}` },
        });
        id = made.customer.id;
      }
      await invoke("quote_save", {
        quote: {
          contactId: id,
          title: draft.title,
          notes: draft.number ? `Imported from quote ${draft.number}${draft.issued ? `, issued ${draft.issued}` : ""}.` : "",
          lines: draft.lines.map((line) => ({ label: line.label, description: line.description, kind: "product", qty: line.qty, unitCost: 0, unitPrice: line.unitPrice, taxable: true, optional: line.optional })),
        },
      });
      setRead(null);
      setMessage("The draft quote is on the Quotes page.");
      openPage("quotes");
    } catch (reason) {
      fail(reason);
    }
  };
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone={settings && !settings.keyStored ? "warn" : "ok"}
        status={settings?.keyStored ? "Ready to read your old quotes and vendor paperwork." : "Save your OpenAI key to start."}
        todo="Pick what the file is, then choose it. Check what was read before it is saved."
        then="Names, emails, phones and addresses are hidden before anything leaves this computer, and put back when the answer comes."
      />
      {settings && (
        <KeySettings
          settings={settings}
          onSave={(key) => extCall<ImportSettings>("ext.import.key_save", { key }).then(setSettings).catch(fail)}
          onRemove={() => extCall<ImportSettings>("ext.import.key_remove").then(setSettings).catch(fail)}
          onModel={(model, which) => extCall<ImportSettings>("ext.import.model_save", { model, which: which ?? "openai" }).then(setSettings).catch(fail)}
        />
      )}
      <div className="flex flex-wrap items-end gap-3">
        <Select label="The file is" value={kind} onChange={(event) => setKind(event.target.value as "quote" | "vendor" | "notes")}>
          <option value="quote">A quote I sent a customer (OpenAI, names hidden)</option>
          <option value="vendor">A vendor's purchase order or invoice (OpenAI, names hidden)</option>
          <option value="notes">A photo of my handwritten notes (local, nothing leaves)</option>
        </Select>
        <label className="cursor-pointer rounded border border-navy px-3 py-2 text-navy">
          {kind === "notes" ? "Choose the photo (JPG or PNG)" : "Choose the file (PDF, Word or text)"}
          <input type="file" accept={kind === "notes" ? "image/jpeg,image/png" : ".pdf,.docx,.txt"} className="sr-only" onChange={(event) => onFile(event.target.files?.[0])} />
        </label>
        {busy && <span className="text-sm text-slate">Reading...</span>}
      </div>
      <p className="text-sm text-slate">Your job cost workbook comes in on the Job Cost Tracker page, without OpenAI.</p>
      {message && <p>{message}</p>}
      {error && <p className="text-coral">{error}</p>}
      {read?.kind === "quote" && <QuotePreview read={read} contacts={contacts} onCreate={onCreate} />}
      {settings?.routes && !read && <RoutesTable routes={settings.routes} />}
      {read?.kind === "vendor" && (
        <VendorPreview
          read={read}
          onKeep={(vendor) =>
            extCall<DraftVendor>("ext.import.vendor_keep", { vendor })
              .then((saved) => {
                setRead(null);
                setMessage(`${saved.name} is in your vendors.`);
              })
              .catch(fail)
          }
        />
      )}
    </div>
  );
}
