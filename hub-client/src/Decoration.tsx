import { extCall } from "../.hub/crates/hub-app/src/kit";
import { useEffect, useState } from "react";
import { Button, PageSummary } from "../.hub/crates/hub-app/src/kit";
import { Select, TextInput } from "../.hub/crates/hub-app/src/kit";
import type { QuoteLineIn as QuoteLine } from "../.hub/crates/hub-app/src/kit";

// R33e. Decoration price lists and decoration on a quote. Every fee is its own quote line, so
// a setup fee, digitizing, a color change, less than minimum, artwork or rush is never
// forgotten. Price lists are confidential and stay on this machine.

export type RunCharge = { qtyFrom: number; levelUpTo: number; cost: number; price: number };
export type Method = {
  id?: number | null;
  name: string;
  levelKind: string;
  minimumQty: number;
  setupCost: number;
  setupPrice: number;
  setupPer: string;
  digitizingCost: number;
  digitizingPrice: number;
  colorChangeCost: number;
  colorChangePrice: number;
  ltmCost: number;
  ltmPrice: number;
  artworkPrice: number;
  rushPercent: number;
  runs: RunCharge[];
};
export type Decorator = { id?: number | null; name: string; notes: string; listDate: string; methods: Method[] };
type Out = { lines: QuoteLine[]; notes: string[]; underMinimum: boolean };

export const BLANK_METHOD: Method = {
  name: "", levelKind: "none", minimumQty: 0, setupCost: 0, setupPrice: 0, setupPer: "location", digitizingCost: 0, digitizingPrice: 0,
  colorChangeCost: 0, colorChangePrice: 0, ltmCost: 0, ltmPrice: 0, artworkPrice: 0, rushPercent: 0, runs: [{ qtyFrom: 1, levelUpTo: 0, cost: 0, price: 0 }],
};

const LEVEL_WORDS: Record<string, string> = { none: "No level", colors: "Colors", stitches_k: "Thousands of stitches" };
const num = (value: string) => Number(value) || 0;

function MethodEditor({ method, onChange, onRemove }: { method: Method; onChange: (method: Method) => void; onRemove: () => void }) {
  const set = (patch: Partial<Method>) => onChange({ ...method, ...patch });
  const fee = (label: string, key: keyof Method) => (
    <TextInput label={label} value={String(method[key] as number)} onChange={(event) => set({ [key]: num(event.target.value) } as Partial<Method>)} />
  );
  const setRun = (index: number, patch: Partial<RunCharge>) => set({ runs: method.runs.map((run, at) => (at === index ? { ...run, ...patch } : run)) });
  return (
    <article className="flex flex-col gap-2 rounded-lg border border-slate/30 bg-white p-4">
      <div className="grid gap-2 md:grid-cols-3">
        <TextInput label="Method" value={method.name} onChange={(event) => set({ name: event.target.value })} />
        <Select label="Priced by" value={method.levelKind} onChange={(event) => set({ levelKind: event.target.value })}>
          {Object.entries(LEVEL_WORDS).map(([value, label]) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </Select>
        {fee("Minimum pieces", "minimumQty")}
        {fee("Setup cost", "setupCost")}
        {fee("Setup price", "setupPrice")}
        <Select label="Setup per" value={method.setupPer} onChange={(event) => set({ setupPer: event.target.value })}>
          <option value="location">Location</option>
          <option value="color">Color</option>
        </Select>
        {fee("Digitizing cost", "digitizingCost")}
        {fee("Digitizing price", "digitizingPrice")}
        {fee("Color change cost", "colorChangeCost")}
        {fee("Color change price", "colorChangePrice")}
        {fee("Less than minimum cost", "ltmCost")}
        {fee("Less than minimum price", "ltmPrice")}
        {fee("Artwork price", "artworkPrice")}
        {fee("Rush percent", "rushPercent")}
      </div>
      <p className="text-sm text-slate">Run charges per piece. A level of 0 covers any number of colors or stitches.</p>
      <table className="text-left">
        <thead>
          <tr>
            <th>From pieces</th>
            <th>Up to level</th>
            <th>Cost each</th>
            <th>Price each</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {method.runs.map((run, index) => (
            <tr key={index}>
              {(["qtyFrom", "levelUpTo", "cost", "price"] as const).map((key) => (
                <td key={key}>
                  <input
                    aria-label={`${method.name || "Method"} run ${index + 1} ${key}`}
                    className="w-20 rounded border border-slate/40 px-1"
                    value={String(run[key])}
                    onChange={(event) => setRun(index, { [key]: num(event.target.value) })}
                  />
                </td>
              ))}
              <td>
                <button type="button" className="text-sm text-slate underline" onClick={() => set({ runs: method.runs.filter((_, at) => at !== index) })}>
                  Remove
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className="flex gap-2">
        <Button variant="secondary" onClick={() => set({ runs: [...method.runs, { qtyFrom: 1, levelUpTo: 0, cost: 0, price: 0 }] })}>
          Add a run charge
        </Button>
        <Button variant="secondary" onClick={onRemove}>
          Remove this method
        </Button>
      </div>
    </article>
  );
}

export function DecoratorForm({
  decorator,
  error,
  onSave,
  onBack,
}: {
  decorator: Decorator;
  error: string;
  onSave: (decorator: Decorator) => void;
  onBack: () => void;
}) {
  const [form, setForm] = useState<Decorator>(decorator);
  return (
    <section className="flex max-w-5xl flex-col gap-3">
      <h1 className="text-2xl">{decorator.id ? form.name : "New decorator"}</h1>
      <div className="grid gap-2 md:grid-cols-2">
        <TextInput label="Decorator" value={form.name} onChange={(event) => setForm({ ...form, name: event.target.value })} />
        <TextInput label="Date on the price list" value={form.listDate} onChange={(event) => setForm({ ...form, listDate: event.target.value })} />
      </div>
      {form.methods.map((method, index) => (
        <MethodEditor
          key={index}
          method={method}
          onChange={(changed) => setForm({ ...form, methods: form.methods.map((item, at) => (at === index ? changed : item)) })}
          onRemove={() => setForm({ ...form, methods: form.methods.filter((_, at) => at !== index) })}
        />
      ))}
      <div>
        <Button variant="secondary" onClick={() => setForm({ ...form, methods: [...form.methods, { ...BLANK_METHOD }] })}>
          Add a method
        </Button>
      </div>
      {error && <p className="text-coral">{error}</p>}
      <div className="flex gap-2">
        <Button onClick={() => onSave(form)}>Save price list</Button>
        <Button variant="secondary" onClick={onBack}>
          Back
        </Button>
      </div>
    </section>
  );
}

export function DecoratorList({ decorators, onOpen }: { decorators: Decorator[]; onOpen: (decorator: Decorator) => void }) {
  if (decorators.length === 0) {
    return <p>No decorator price lists yet.</p>;
  }
  return (
    <ul className="flex flex-col gap-1">
      {decorators.map((decorator) => (
        <li key={decorator.id ?? decorator.name}>
          <button type="button" className="text-navy underline" onClick={() => onOpen(decorator)}>
            {decorator.name}
          </button>
          : {decorator.methods.map((method) => method.name).join(", ") || "no methods yet"}
          {decorator.listDate ? `, list dated ${decorator.listDate}` : ""}
        </li>
      ))}
    </ul>
  );
}

type Place = { name: string; level: string };

// R33e. Decoration on a quote: pick the method, the pieces, each location with its colors or
// stitches, and the fees that apply. The Hub works out the lines.
export function AddDecoration({ onAdd }: { onAdd: (lines: QuoteLine[]) => void }) {
  const [decorators, setDecorators] = useState<Decorator[]>([]);
  const [methodId, setMethodId] = useState("");
  const [qty, setQty] = useState("");
  const [places, setPlaces] = useState<Place[]>([{ name: "Left chest", level: "" }]);
  const [digitizing, setDigitizing] = useState(false);
  const [changes, setChanges] = useState("0");
  const [artwork, setArtwork] = useState(false);
  const [rush, setRush] = useState(false);
  const [preview, setPreview] = useState<Out | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    extCall<Decorator[]>("ext.decoration.board")
      .then(setDecorators)
      .catch(() => setDecorators([]));
  }, []);

  if (decorators.length === 0) {
    return null;
  }
  return (
    <section className="flex flex-col gap-2 rounded-lg border border-slate/30 bg-white p-4">
      <h2 className="text-lg font-semibold text-navy">Add decoration</h2>
      <div className="flex flex-wrap items-end gap-3">
        <Select label="Decorator and method" value={methodId} onChange={(event) => setMethodId(event.target.value)}>
          <option value="">Pick one</option>
          {decorators.flatMap((decorator) =>
            decorator.methods.map((method) => (
              <option key={method.id ?? method.name} value={String(method.id)}>
                {decorator.name}: {method.name}
              </option>
            )),
          )}
        </Select>
        <TextInput label="Pieces" value={qty} onChange={(event) => setQty(event.target.value)} />
      </div>
      {places.map((place, index) => (
        <div key={index} className="flex flex-wrap items-end gap-3">
          <TextInput label="Location" value={place.name} onChange={(event) => setPlaces(places.map((item, at) => (at === index ? { ...item, name: event.target.value } : item)))} />
          <TextInput
            label="Colors or thousands of stitches"
            value={place.level}
            onChange={(event) => setPlaces(places.map((item, at) => (at === index ? { ...item, level: event.target.value } : item)))}
          />
          {places.length > 1 && (
            <button type="button" className="text-sm text-slate underline" onClick={() => setPlaces(places.filter((_, at) => at !== index))}>
              Remove
            </button>
          )}
        </div>
      ))}
      <div className="flex flex-wrap items-center gap-4">
        <Button variant="secondary" onClick={() => setPlaces([...places, { name: "", level: "" }])}>
          Add a location
        </Button>
        <label className="flex items-center gap-2">
          <input type="checkbox" checked={digitizing} onChange={(event) => setDigitizing(event.target.checked)} />
          New digitizing
        </label>
        <label className="flex items-center gap-2">
          <input type="checkbox" checked={artwork} onChange={(event) => setArtwork(event.target.checked)} />
          Artwork
        </label>
        <label className="flex items-center gap-2">
          <input type="checkbox" checked={rush} onChange={(event) => setRush(event.target.checked)} />
          Rush
        </label>
        <TextInput label="Color changes" value={changes} onChange={(event) => setChanges(event.target.value)} />
      </div>
      <div>
        <Button
          variant="secondary"
          onClick={() => {
            setError("");
            extCall<Out>("ext.decoration.lines", {
              ask: {
                methodId: Number(methodId),
                qty: num(qty),
                locations: places.map((place) => ({ name: place.name, level: num(place.level) })),
                newDigitizing: digitizing,
                colorChanges: num(changes),
                artwork,
                rush,
              },
            })
              .then(setPreview)
              .catch((value: unknown) => setError(typeof value === "string" ? value : "That did not work."));
          }}
        >
          Work out the decoration
        </Button>
      </div>
      {error && <p className="text-coral">{error}</p>}
      {preview && (
        <div className="flex flex-col gap-1">
          {preview.notes.map((note) => (
            <p key={note} className={note.includes("minimum") ? "text-coral" : ""}>
              {note}
            </p>
          ))}
          <ul>
            {preview.lines.map((line) => (
              <li key={line.label}>
                {line.qty} x {line.label}: cost ${line.unitCost.toFixed(2)}, price ${line.unitPrice.toFixed(2)}
              </li>
            ))}
          </ul>
          <div>
            <Button
              onClick={() => {
                onAdd(preview.lines);
                setPreview(null);
              }}
            >
              Add to the quote
            </Button>
          </div>
        </div>
      )}
    </section>
  );
}

// The Decoration page: the decorators' price lists, each fee its own line on a quote.
export function DecorationPage() {
  const [decorators, setDecorators] = useState<Decorator[]>([]);
  const [decorator, setDecorator] = useState<Decorator | null>(null);
  const [error, setError] = useState("");
  const fail = (value: unknown) => setError(typeof value === "string" ? value : "That did not work.");
  function load() {
    extCall<Decorator[]>("ext.decoration.board").then(setDecorators).catch(fail);
  }
  useEffect(load, []);
  if (decorator) {
    return (
      <DecoratorForm
        key={decorator.id ?? "new"}
        decorator={decorator}
        error={error}
        onSave={(value) => {
          setError("");
          extCall<Decorator>("ext.decoration.save", { decorator: value }).then(setDecorator).catch(fail);
        }}
        onBack={() => {
          setDecorator(null);
          setError("");
          load();
        }}
      />
    );
  }
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone="ok"
        status={decorators.length === 1 ? "1 decorator price list." : `${decorators.length} decorator price lists.`}
        todo="Add each decorator's price list: run charges by quantity and colors or stitches, and every fee."
        then="Quotes add decoration from here. Each fee is its own line."
      >
        <Button onClick={() => setDecorator({ name: "", notes: "", listDate: "", methods: [] })}>Add a decorator price list</Button>
      </PageSummary>
      {error && <p className="text-coral">{error}</p>}
      <DecoratorList decorators={decorators} onOpen={setDecorator} />
    </div>
  );
}
