import { extCall } from "../.hub/crates/hub-app/src/kit";

/** Today on this computer, so late jobs follow local time. */
export function localDay(at = new Date()): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}`;
}

/** A production command with today's local date added. */
function call<T>(name: string, input: Record<string, unknown> = {}): Promise<T> {
  return extCall<T>(name, { ...input, today: localDay() });
}
import { useEffect, useState } from "react";
import { Button } from "../.hub/crates/hub-app/src/kit";
import { Select, TextInput } from "../.hub/crates/hub-app/src/kit";
import { PageSummary } from "../.hub/crates/hub-app/src/kit";
import { CopyOverlay, Letterhead, type DocBusiness } from "../.hub/crates/hub-app/src/kit";
import { COST_CATEGORIES } from "./Tracker";
import { ArtworkSection } from "./Artwork";
import { SalesOrderButton } from "./SalesOrder";
import { JobMail } from "./Mail";
import { TrackingStatus } from "./Shipping";
import { AddToCalendar } from "./links";

// R33h. Production and delivery. One column per step, in the owner's own steps. A job is late
// when its in-hands date has passed and nothing is delivered. Receiving counts every purchase
// order line as good, short or damaged. The delivery receipt lists items with no prices. Job
// cost at close sets the real cost beside the price.

export type Card = {
  invoiceId: number;
  number: string;
  customer: string;
  title: string;
  stage: string;
  inHands: string;
  late: boolean;
  openPos: number;
  issues: number;
  artwork?: "none" | "waiting" | "accepted";
  delivered: boolean;
  closed: boolean;
};
export type Board = { cards: Card[]; stages: string[]; deliveryHow: string[]; defaultStages: boolean };
type PoLine = { label: string; qty: number; unitCost: number };
type Receipt = { label: string; ordered: number; good: number; short: number; damaged: number; note: string; receivedOn: string; recordedBy: string };
type Delivery = { id: number; number: string; deliveredOn: string; how: string; tracking: string; receivedBy: string; note: string };
export type JobCost = {
  price: number;
  pricedCost: number;
  poCost: number;
  otherLineCost: number;
  extraCosts: [string, number][];
  actualCost: number;
  grossProfit: number;
  grossMargin: number | null;
};
export type Job = {
  card: Card;
  stages: string[];
  purchaseOrders: { po: { id: number; number: string; vendor: string; status: string; lines: PoLine[]; cost: number }; receipts: Receipt[] }[];
  deliveries: Delivery[];
  cost: JobCost;
  events: { action: string; note: string; who: string; at: number }[];
};
export type DeliveryCopy = {
  number: string;
  invoiceNumber: string;
  title: string;
  business: DocBusiness | null;
  customer: { name: string; company: string; email: string; phone: string; address: string; city: string; state: string; zip: string; customerNumber: string | null };
  deliveredOn: string;
  how: string;
  tracking: string;
  receivedBy: string;
  note: string;
  items: [string, number][];
};

const money = (value: number) => `$${value.toFixed(2)}`;
const today = () => new Date().toISOString().slice(0, 10);

export function DeliveryCopyView({ copy }: { copy: DeliveryCopy }) {
  return (
    <article className="print-area flex flex-col gap-4 bg-white p-8 text-ink">
      <Letterhead business={copy.business} kind="Delivery receipt" number={copy.number} date={copy.deliveredOn} customer={copy.customer} />
      <p>
        For invoice {copy.invoiceNumber}
        {copy.title ? `, ${copy.title}` : ""}. {copy.how[0]?.toUpperCase()}
        {copy.how.slice(1)}
        {copy.tracking ? `, tracking ${copy.tracking}` : ""}.
      </p>
      <table className="w-full text-left">
        <thead>
          <tr className="border-b border-slate/40">
            <th>Item</th>
            <th className="text-right">Qty</th>
          </tr>
        </thead>
        <tbody>
          {copy.items.map(([label, qty], index) => (
            <tr key={index} className="border-b border-slate/20">
              <td>{label}</td>
              <td className="text-right">{qty}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {copy.note && <p>{copy.note}</p>}
      <p className="mt-8">Received by: {copy.receivedBy || "______________________________"}</p>
      <p>Signature: ______________________________</p>
    </article>
  );
}

function ReceiveForm({ po, onReceive }: { po: Job["purchaseOrders"][number]["po"]; onReceive: (lines: { line: number; good: number; short: number; damaged: number }[], note: string, receivedOn: string) => void }) {
  const [counts, setCounts] = useState(po.lines.map((line) => ({ good: String(line.qty), short: "0", damaged: "0" })));
  const [note, setNote] = useState("");
  const [on, setOn] = useState(today());
  const set = (index: number, key: "good" | "short" | "damaged", value: string) => setCounts(counts.map((item, at) => (at === index ? { ...item, [key]: value } : item)));
  return (
    <div className="flex flex-col gap-2 rounded border border-slate/30 p-3">
      <table className="w-full text-left" aria-label={`Receive ${po.number}`}>
        <thead>
          <tr>
            <th>Item</th>
            <th>Ordered</th>
            <th>Good</th>
            <th>Short</th>
            <th>Damaged</th>
          </tr>
        </thead>
        <tbody>
          {po.lines.map((line, index) => (
            <tr key={index}>
              <td>{line.label}</td>
              <td>{line.qty}</td>
              {(["good", "short", "damaged"] as const).map((key) => (
                <td key={key}>
                  <input aria-label={`${line.label} ${key}`} className="w-16 rounded border border-slate/40 px-1" value={counts[index][key]} onChange={(event) => set(index, key, event.target.value)} />
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      <div className="flex flex-wrap items-end gap-2">
        <TextInput label="Date received" value={on} onChange={(event) => setOn(event.target.value)} />
        <TextInput label="What you found" value={note} onChange={(event) => setNote(event.target.value)} />
        <Button
          variant="secondary"
          onClick={() =>
            onReceive(
              counts.map((item, line) => ({ line, good: Number(item.good) || 0, short: Number(item.short) || 0, damaged: Number(item.damaged) || 0 })),
              note,
              on,
            )
          }
        >
          Record what came in
        </Button>
      </div>
    </div>
  );
}

export function JobDetail({
  job,
  deliveryHow,
  error,
  onMove,
  onInHands,
  onReceive,
  onDeliver,
  onDeliveryCopy,
  onAddCost,
  onClose,
  onBack,
}: {
  job: Job;
  deliveryHow: string[];
  error: string;
  onMove: (stage: string, note: string) => void;
  onInHands: (date: string) => void;
  onReceive: (poId: number, lines: { line: number; good: number; short: number; damaged: number }[], note: string, receivedOn: string) => void;
  onDeliver: (delivery: { deliveredOn: string; how: string; tracking: string; receivedBy: string; note: string }, release?: string) => void;
  onDeliveryCopy: (id: number) => void;
  onAddCost: (label: string, amount: number, category: string) => void;
  onClose: () => void;
  onBack: () => void;
}) {
  const { card, cost } = job;
  const [stage, setStage] = useState(card.stage);
  const [note, setNote] = useState("");
  const [inHands, setInHands] = useState(card.inHands);
  const [receiving, setReceiving] = useState<number | null>(null);
  const [delivery, setDelivery] = useState({ deliveredOn: today(), how: deliveryHow[0] ?? "", tracking: "", receivedBy: "", note: "" });
  const [release, setRelease] = useState("");
  const [extra, setExtra] = useState({ label: "", amount: "", category: "additional" });
  const open = !card.closed;
  return (
    <section className="flex max-w-5xl flex-col gap-3">
      <h1 className="text-2xl">
        {card.number} {card.title}
      </h1>
      <p>
        {card.customer}. On {card.stage}.{card.inHands ? ` In hands ${card.inHands}.` : ""}
        {card.closed ? " Closed." : ""}
      </p>
      <AddToCalendar title={`In hands: ${card.number} ${card.title}`} date={card.inHands} details={card.customer} />
      {card.late && <p className="font-semibold text-coral">Past the in-hands date and not delivered.</p>}
      {error && <p className="text-coral">{error}</p>}
      {open && (
        <div className="flex flex-wrap items-end gap-2">
          <Select label="Step" value={stage} onChange={(event) => setStage(event.target.value)}>
            {job.stages.map((step) => (
              <option key={step} value={step}>
                {step}
              </option>
            ))}
          </Select>
          <TextInput label="Note" value={note} onChange={(event) => setNote(event.target.value)} />
          <Button onClick={() => onMove(stage, note)}>Move</Button>
          <TextInput label="In-hands date" value={inHands} onChange={(event) => setInHands(event.target.value)} />
          <Button variant="secondary" onClick={() => onInHands(inHands)}>
            Save date
          </Button>
        </div>
      )}

      <h2 className="text-lg font-semibold text-navy">Receive and inspect</h2>
      {job.purchaseOrders.length === 0 && <p>No purchase orders yet. Make them on the invoice.</p>}
      {job.purchaseOrders.map(({ po, receipts }) => (
        <div key={po.id} className="flex flex-col gap-1">
          <p>
            {po.number}, {po.vendor}, {po.status}.
          </p>
          {receipts.map((line, index) => (
            <p key={index} className={line.short > 0 || line.damaged > 0 ? "text-coral" : "text-sm"}>
              {line.receivedOn}: {line.label}, {line.good} good of {line.ordered}
              {line.short > 0 ? `, ${line.short} short` : ""}
              {line.damaged > 0 ? `, ${line.damaged} damaged` : ""}
              {line.note ? `. ${line.note}` : ""}
            </p>
          ))}
          {open &&
            (receiving === po.id ? (
              <ReceiveForm
                po={po}
                onReceive={(lines, text, on) => {
                  onReceive(po.id, lines, text, on);
                  setReceiving(null);
                }}
              />
            ) : (
              <div>
                <Button variant="secondary" onClick={() => setReceiving(po.id)}>
                  Receive {po.number}
                </Button>
              </div>
            ))}
        </div>
      ))}

      <h2 className="text-lg font-semibold text-navy">Delivery</h2>
      <ul>
        {job.deliveries.map((item) => (
          <li key={item.id} className="flex flex-wrap items-center gap-2">
            <span>
              {item.number}: {item.deliveredOn}, {item.how}
              {item.receivedBy ? `, received by ${item.receivedBy}` : ""}.
            </span>
            <TrackingStatus tracking={item.tracking} />
            <button type="button" className="text-navy underline" onClick={() => onDeliveryCopy(item.id)}>
              Delivery receipt
            </button>
          </li>
        ))}
      </ul>
      {open && (
        <div className="flex flex-wrap items-end gap-2">
          <TextInput label="Delivered on" value={delivery.deliveredOn} onChange={(event) => setDelivery({ ...delivery, deliveredOn: event.target.value })} />
          <Select label="How" value={delivery.how} onChange={(event) => setDelivery({ ...delivery, how: event.target.value })}>
            {deliveryHow.map((how) => (
              <option key={how} value={how}>
                {how}
              </option>
            ))}
          </Select>
          <TextInput label="Tracking" value={delivery.tracking} onChange={(event) => setDelivery({ ...delivery, tracking: event.target.value })} />
          <TextInput label="Received by" value={delivery.receivedBy} onChange={(event) => setDelivery({ ...delivery, receivedBy: event.target.value })} />
          <TextInput label="Release before payment (owner): reason" value={release} onChange={(event) => setRelease(event.target.value)} />
          <Button variant="secondary" onClick={() => onDeliver(delivery, release)}>
            Record delivery
          </Button>
        </div>
      )}

      <h2 className="text-lg font-semibold text-navy">Job cost</h2>
      <dl className="grid grid-cols-2 gap-1 text-sm md:grid-cols-4" aria-label="Job cost">
        <dt className="text-slate">Price</dt>
        <dd>{money(cost.price)}</dd>
        <dt className="text-slate">Cost when priced</dt>
        <dd>{money(cost.pricedCost)}</dd>
        <dt className="text-slate">Purchase orders</dt>
        <dd>{money(cost.poCost)}</dd>
        <dt className="text-slate">Lines on no purchase order</dt>
        <dd>{money(cost.otherLineCost)}</dd>
        {cost.extraCosts.map(([label, amount], index) => (
          <div key={index} className="contents">
            <dt className="text-slate">{label}</dt>
            <dd>{money(amount)}</dd>
          </div>
        ))}
        <dt className="text-slate">Actual cost</dt>
        <dd className="font-semibold">{money(cost.actualCost)}</dd>
        <dt className="text-slate">Gross profit</dt>
        <dd className={cost.grossProfit < 0 ? "font-semibold text-coral" : "font-semibold"}>
          {money(cost.grossProfit)}
          {cost.grossMargin === null ? "" : `, ${Math.round(cost.grossMargin * 100)}%`}
        </dd>
      </dl>
      {open && (
        <div className="flex flex-wrap items-end gap-2">
          <TextInput label="Other cost, such as freight" value={extra.label} onChange={(event) => setExtra({ ...extra, label: event.target.value })} />
          <TextInput label="Cost amount" value={extra.amount} onChange={(event) => setExtra({ ...extra, amount: event.target.value })} />
          <Select label="Tracker column" value={extra.category} onChange={(event) => setExtra({ ...extra, category: event.target.value })}>
            {COST_CATEGORIES.map((category) => (
              <option key={category.id} value={category.id}>
                {category.label}
              </option>
            ))}
          </Select>
          <Button variant="secondary" onClick={() => onAddCost(extra.label, Number(extra.amount) || 0, extra.category)}>
            Add cost
          </Button>
          <Button onClick={onClose}>Close the job</Button>
        </div>
      )}
      <Button variant="secondary" onClick={onBack}>
        Back to the board
      </Button>
      <section aria-label="History">
        <h2 className="text-lg font-semibold text-navy">History</h2>
        <ul className="text-sm">
          {job.events.map((event, index) => (
            <li key={index}>
              {new Date(event.at * 1000).toLocaleString()}: {event.action} by {event.who}
              {event.note ? `. ${event.note}` : ""}
            </li>
          ))}
        </ul>
      </section>
    </section>
  );
}

export function ProductionColumns({ board, onOpen }: { board: Board; onOpen: (id: number) => void }) {
  const known = new Set(board.stages);
  const columns = [...board.stages, ...Array.from(new Set(board.cards.map((card) => card.stage))).filter((stage) => !known.has(stage))];
  return (
    <div className="flex gap-3 overflow-x-auto">
      {columns.map((stage) => (
        <section key={stage} aria-label={stage} className="flex min-w-48 flex-1 flex-col gap-2 rounded bg-cream p-2">
          <h2 className="font-semibold text-navy">{stage}</h2>
          {board.cards
            .filter((card) => card.stage === stage)
            .map((card) => (
              <button key={card.invoiceId} type="button" onClick={() => onOpen(card.invoiceId)} className={`rounded border bg-white p-2 text-left ${card.late ? "border-coral" : "border-slate/30"}`}>
                <p className="font-semibold">{card.number}</p>
                <p>{card.customer}</p>
                <p className="text-sm">{card.title}</p>
                {card.inHands && <p className={card.late ? "text-sm text-coral" : "text-sm"}>In hands {card.inHands}{card.late ? ", late" : ""}</p>}
                {card.openPos > 0 && <p className="text-sm">{card.openPos} purchase order{card.openPos === 1 ? "" : "s"} not received</p>}
                {card.issues > 0 && <p className="text-sm text-coral">{card.issues} receiving problem{card.issues === 1 ? "" : "s"}</p>}
                {card.artwork === "waiting" && <p className="text-sm text-coral">Artwork waiting for acceptance</p>}
                {card.artwork === "accepted" && <p className="text-sm">Artwork accepted</p>}
                {card.delivered && <p className="text-sm">Delivered</p>}
                {card.closed && <p className="text-sm">Closed</p>}
              </button>
            ))}
        </section>
      ))}
    </div>
  );
}

/** Her own production steps, in order. Jobs already on a step keep it. Only the owner can save. */
export function StepsEditor({ stages, starting, onSave }: { stages: string[]; starting: boolean; onSave: (steps: string) => void }) {
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState(stages.join(", "));
  if (!editing) {
    return (
      <p className="text-sm text-slate">
        Steps: {stages.join(", ")}.{starting ? " These are the starting steps." : ""}{" "}
        <button type="button" className="text-navy underline" onClick={() => { setText(stages.join(", ")); setEditing(true); }}>
          Edit steps
        </button>
      </p>
    );
  }
  return (
    <div className="flex flex-wrap items-end gap-2">
      <TextInput label="Your steps, in order, separated by commas" value={text} onChange={(event) => setText(event.target.value)} />
      <Button onClick={() => { onSave(text); setEditing(false); }}>Save steps</Button>
      <Button variant="secondary" onClick={() => setEditing(false)}>
        Cancel
      </Button>
    </div>
  );
}

export function Production() {
  const [showClosed, setShowClosed] = useState(false);
  const [board, setBoard] = useState<Board | null>(null);
  const [job, setJob] = useState<Job | null>(null);
  const [copy, setCopy] = useState<DeliveryCopy | null>(null);
  const [error, setError] = useState("");
  const fail = (value: unknown) => setError(typeof value === "string" ? value : "That did not work.");
  const show = (next: Job) => {
    setError("");
    setJob(next);
  };
  function load() {
    call<Board>("ext.production.board", { showClosed }).then(setBoard).catch(fail);
  }
  useEffect(load, [showClosed]);

  const overlay = copy && (
    <CopyOverlay onClose={() => setCopy(null)}>
      <DeliveryCopyView copy={copy} />
    </CopyOverlay>
  );

  if (job && board) {
    const id = job.card.invoiceId;
    return (
      <>
        <JobDetail
          key={`${id}-${job.events.length}`}
          job={job}
          deliveryHow={board.deliveryHow}
          error={error}
          onMove={(stage, note) => call<Job>("ext.production.move", { id, stage, note }).then(show).catch(fail)}
          onInHands={(date) => call<Job>("ext.production.in_hands", { id, date }).then(show).catch(fail)}
          onReceive={(poId, lines, note, receivedOn) => call<Job>("ext.production.receive", { poId, lines, note, receivedOn }).then(show).catch(fail)}
          onDeliver={(delivery, release) => call<Job>("ext.production.deliver", { id, delivery, release: release ?? "" }).then(show).catch(fail)}
          onDeliveryCopy={(deliveryId) => call<DeliveryCopy>("ext.production.delivery_copy", { id: deliveryId }).then(setCopy).catch(fail)}
          onAddCost={(label, amount, category) => call<Job>("ext.production.cost_add", { id, label, amount, category }).then(show).catch(fail)}
          onClose={() => call<Job>("ext.production.close", { id }).then(show).catch(fail)}
          onBack={() => {
            setJob(null);
            setError("");
            load();
          }}
        />
        <SalesOrderButton invoiceId={id} />
        <ArtworkSection invoiceId={id} />
        <JobMail invoiceId={id} />
        {overlay}
      </>
    );
  }

  const cards = board?.cards ?? [];
  const late = cards.filter((card) => card.late).length;
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone={late > 0 ? "warn" : "ok"}
        status={late > 0 ? `${late} job${late === 1 ? " is" : "s are"} past the in-hands date.` : `${cards.length} job${cards.length === 1 ? "" : "s"} on the board.`}
        todo="Open a job to move it, receive what came in, record the delivery and close it with its real cost."
        then="Every invoice from a won quote is a job here."
      />
      {board && <StepsEditor stages={board.stages} starting={board.defaultStages} onSave={(steps) => call<Board>("ext.production.stages_save", { steps, showClosed }).then(setBoard).catch(fail)} />}
      {error && <p className="text-coral">{error}</p>}
      <label className="flex items-center gap-2">
        <input type="checkbox" checked={showClosed} onChange={(event) => setShowClosed(event.target.checked)} />
        Show closed jobs
      </label>
      {board && (cards.length === 0 ? <p>No jobs yet. A won quote becomes an invoice, and the invoice becomes a job here.</p> : <ProductionColumns board={board} onOpen={(id) => call<Job>("ext.production.get", { id }).then(show).catch(fail)} />)}
      {overlay}
    </div>
  );
}
