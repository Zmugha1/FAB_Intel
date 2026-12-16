import { extCall } from "../.hub/crates/hub-app/src/kit";
import { useEffect, useState } from "react";
import { Button } from "../.hub/crates/hub-app/src/kit";
import { Select, TextArea, TextInput } from "../.hub/crates/hub-app/src/kit";
import { PageSummary } from "../.hub/crates/hub-app/src/kit";
import type { QuoteLineIn as QuoteLine } from "../.hub/crates/hub-app/src/kit";
import { DecoratorForm, DecoratorList, type Decorator } from "./Decoration";

// R33d. Products and collections. Price breaks, sizes with upcharges and colors live here; the
// Hub turns them into quote lines in code, in cents. Supplier, item number and cost stay
// internal: a customer document leaves them out.

export type PriceBreak = { qtyFrom: number; net: number; retail: number };
export type SizeOption = { size: string; upchargeCost: number; upchargePrice: number };
export type Product = {
  id?: number | null;
  name: string;
  category: string;
  supplier: string;
  supplierItem: string;
  description: string;
  imprint: string;
  productionDays: number | null;
  shipsFrom: string;
  madeInUsa: boolean;
  safety: string;
  minimumQty: number;
  closeout: boolean;
  notes: string;
  breaks: PriceBreak[];
  sizes: SizeOption[];
  colors: string[];
};
export type ProductRow = {
  id: number;
  name: string;
  category: string;
  supplier: string;
  minimumQty: number;
  fromNet: number | null;
  closeout: boolean;
  apparel: boolean;
};
export type CollectionItem = { productId: number; qty: number; name?: string };
export type Collection = { id?: number | null; name: string; price: number; notes: string; items: CollectionItem[]; cost?: number; margin?: number | null };
export type LinesOut = { lines: QuoteLine[]; notes: string[]; underMinimum: boolean };
type Board = { products: ProductRow[]; collections: Collection[] };

export const BLANK_PRODUCT: Product = {
  name: "", category: "", supplier: "", supplierItem: "", description: "", imprint: "", productionDays: null, shipsFrom: "",
  madeInUsa: false, safety: "", minimumQty: 0, closeout: false, notes: "", breaks: [{ qtyFrom: 1, net: 0, retail: 0 }], sizes: [], colors: [],
};

const money = (value: number) => `$${value.toFixed(2)}`;

// Common apparel sizes, offered with one click.
export const APPAREL_SIZES = ["XS", "S", "M", "L", "XL", "2XL", "3XL", "4XL"];

export function ProductForm({
  product,
  error,
  onSave,
  onBack,
}: {
  product: Product;
  error: string;
  onSave: (product: Product) => void;
  onBack: () => void;
}) {
  const [form, setForm] = useState<Product>(product);
  const [colors, setColors] = useState(product.colors.join(", "));
  const set = (patch: Partial<Product>) => setForm({ ...form, ...patch });
  const setBreak = (index: number, patch: Partial<PriceBreak>) => set({ breaks: form.breaks.map((item, at) => (at === index ? { ...item, ...patch } : item)) });
  const setSize = (index: number, patch: Partial<SizeOption>) => set({ sizes: form.sizes.map((item, at) => (at === index ? { ...item, ...patch } : item)) });
  return (
    <section className="flex max-w-4xl flex-col gap-3">
      <h1 className="text-2xl">{product.id ? form.name : "New product"}</h1>
      <div className="grid gap-3 md:grid-cols-2">
        <TextInput label="Product name" value={form.name} onChange={(event) => set({ name: event.target.value })} />
        <TextInput label="Category" value={form.category} onChange={(event) => set({ category: event.target.value })} />
        <TextInput label="Supplier (internal)" value={form.supplier} onChange={(event) => set({ supplier: event.target.value })} />
        <TextInput label="Supplier item number (internal)" value={form.supplierItem} onChange={(event) => set({ supplierItem: event.target.value })} />
        <TextInput label="Minimum quantity" value={String(form.minimumQty)} onChange={(event) => set({ minimumQty: Number(event.target.value) || 0 })} />
        <TextInput
          label="Production days"
          value={form.productionDays === null ? "" : String(form.productionDays)}
          onChange={(event) => set({ productionDays: event.target.value === "" ? null : Number(event.target.value) })}
        />
        <TextInput label="Ships from" value={form.shipsFrom} onChange={(event) => set({ shipsFrom: event.target.value })} />
        <TextInput label="Imprint information" value={form.imprint} onChange={(event) => set({ imprint: event.target.value })} />
      </div>
      <TextArea label="Description the customer sees" value={form.description} onChange={(event) => set({ description: event.target.value })} />
      <TextInput label="Safety warnings" value={form.safety} onChange={(event) => set({ safety: event.target.value })} />
      <div className="flex flex-wrap gap-4">
        <label className="flex items-center gap-2">
          <input type="checkbox" checked={form.madeInUsa} onChange={(event) => set({ madeInUsa: event.target.checked })} />
          Made in USA
        </label>
        <label className="flex items-center gap-2">
          <input type="checkbox" checked={form.closeout} onChange={(event) => set({ closeout: event.target.checked })} />
          Closeout
        </label>
      </div>

      <h2 className="text-lg font-semibold text-navy">Price breaks</h2>
      <p className="text-sm text-slate">From each quantity up: the supplier's net cost and the list price. The total quantity on a quote picks the break.</p>
      <table className="text-left">
        <thead>
          <tr>
            <th>From quantity</th>
            <th>Net cost</th>
            <th>List price</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {form.breaks.map((item, index) => (
            <tr key={index}>
              <td>
                <input aria-label={`Break ${index + 1} from quantity`} className="w-24 rounded border border-slate/40 px-2" value={String(item.qtyFrom)} onChange={(event) => setBreak(index, { qtyFrom: Number(event.target.value) || 0 })} />
              </td>
              <td>
                <input aria-label={`Break ${index + 1} net cost`} className="w-24 rounded border border-slate/40 px-2" value={String(item.net)} onChange={(event) => setBreak(index, { net: Number(event.target.value) || 0 })} />
              </td>
              <td>
                <input aria-label={`Break ${index + 1} list price`} className="w-24 rounded border border-slate/40 px-2" value={String(item.retail)} onChange={(event) => setBreak(index, { retail: Number(event.target.value) || 0 })} />
              </td>
              <td>
                <button type="button" className="text-sm text-slate underline" onClick={() => set({ breaks: form.breaks.filter((_, at) => at !== index) })}>
                  Remove
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <div>
        <Button variant="secondary" onClick={() => set({ breaks: [...form.breaks, { qtyFrom: 0, net: 0, retail: 0 }] })}>
          Add a break
        </Button>
      </div>

      <h2 className="text-lg font-semibold text-navy">Sizes and colors</h2>
      <p className="text-sm text-slate">For apparel. Leave empty for a product with no sizes.</p>
      {form.sizes.map((item, index) => (
        <div key={index} className="flex flex-wrap items-end gap-2">
          <TextInput label="Size" value={item.size} onChange={(event) => setSize(index, { size: event.target.value })} />
          <TextInput label="Upcharge cost" value={String(item.upchargeCost)} onChange={(event) => setSize(index, { upchargeCost: Number(event.target.value) || 0 })} />
          <TextInput label="Upcharge price" value={String(item.upchargePrice)} onChange={(event) => setSize(index, { upchargePrice: Number(event.target.value) || 0 })} />
          <button type="button" className="text-sm text-slate underline" onClick={() => set({ sizes: form.sizes.filter((_, at) => at !== index) })}>
            Remove
          </button>
        </div>
      ))}
      <div className="flex flex-wrap gap-2">
        <Button variant="secondary" onClick={() => set({ sizes: [...form.sizes, { size: "", upchargeCost: 0, upchargePrice: 0 }] })}>
          Add a size
        </Button>
        {form.sizes.length === 0 && (
          <Button variant="secondary" onClick={() => set({ sizes: APPAREL_SIZES.map((size) => ({ size, upchargeCost: 0, upchargePrice: 0 })) })}>
            Use XS to 4XL
          </Button>
        )}
      </div>
      <TextInput label="Colors, separated by commas" value={colors} onChange={(event) => setColors(event.target.value)} />
      <TextArea label="Notes (internal)" value={form.notes} onChange={(event) => set({ notes: event.target.value })} />
      {error && <p className="text-coral">{error}</p>}
      <div className="flex gap-2">
        <Button onClick={() => onSave({ ...form, colors: colors.split(",").map((color) => color.trim()).filter(Boolean) })}>Save product</Button>
        <Button variant="secondary" onClick={onBack}>
          Back to products
        </Button>
      </div>
    </section>
  );
}

export function CollectionForm({
  collection,
  products,
  error,
  onSave,
  onBack,
}: {
  collection: Collection;
  products: ProductRow[];
  error: string;
  onSave: (collection: Collection) => void;
  onBack: () => void;
}) {
  const [form, setForm] = useState<Collection>(collection);
  const set = (patch: Partial<Collection>) => setForm({ ...form, ...patch });
  return (
    <section className="flex max-w-3xl flex-col gap-3">
      <h1 className="text-2xl">{collection.id ? form.name : "New collection"}</h1>
      <TextInput label="Collection name" value={form.name} onChange={(event) => set({ name: event.target.value })} />
      <TextInput label="Sells for" value={String(form.price)} onChange={(event) => set({ price: Number(event.target.value) || 0 })} />
      {form.items.map((item, index) => (
        <div key={index} className="flex flex-wrap items-end gap-2">
          <Select
            label="Product"
            value={String(item.productId || "")}
            onChange={(event) => set({ items: form.items.map((row, at) => (at === index ? { ...row, productId: Number(event.target.value) } : row)) })}
          >
            <option value="">Pick a product</option>
            {products.map((product) => (
              <option key={product.id} value={String(product.id)}>
                {product.name}
              </option>
            ))}
          </Select>
          <TextInput
            label="Quantity"
            value={String(item.qty)}
            onChange={(event) => set({ items: form.items.map((row, at) => (at === index ? { ...row, qty: Number(event.target.value) || 0 } : row)) })}
          />
          <button type="button" className="text-sm text-slate underline" onClick={() => set({ items: form.items.filter((_, at) => at !== index) })}>
            Remove
          </button>
        </div>
      ))}
      <div>
        <Button variant="secondary" onClick={() => set({ items: [...form.items, { productId: 0, qty: 1 }] })}>
          Add a product
        </Button>
      </div>
      {collection.cost !== undefined && (
        <p>
          Cost {money(collection.cost)}.{" "}
          {collection.margin === null || collection.margin === undefined ? "" : `Gross margin ${Math.round(collection.margin * 100)}%.`}
        </p>
      )}
      <TextArea label="Notes" value={form.notes} onChange={(event) => set({ notes: event.target.value })} />
      {error && <p className="text-coral">{error}</p>}
      <div className="flex gap-2">
        <Button onClick={() => onSave(form)}>Save collection</Button>
        <Button variant="secondary" onClick={onBack}>
          Back to products
        </Button>
      </div>
    </section>
  );
}

// R33d. Picks a product or a collection and turns it into quote lines through the Hub. Used in
// the quote editor.
export function AddFromProducts({ onAdd }: { onAdd: (lines: QuoteLine[]) => void }) {
  const [board, setBoard] = useState<Board | null>(null);
  const [productId, setProductId] = useState("");
  const [product, setProduct] = useState<Product | null>(null);
  const [grid, setGrid] = useState<Record<string, string>>({});
  const [qty, setQty] = useState("");
  const [collectionId, setCollectionId] = useState("");
  const [sets, setSets] = useState("1");
  const [preview, setPreview] = useState<LinesOut | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    extCall<Board>("ext.products.board", { search: null })
      .then(setBoard)
      .catch(() => setBoard(null));
  }, []);

  if (!board || (board.products.length === 0 && board.collections.length === 0)) {
    return null;
  }
  const fail = (value: unknown) => setError(typeof value === "string" ? value : "That did not work.");
  const colors = product?.colors.length ? product.colors : [""];
  const sizes = product?.sizes.length ? product.sizes.map((item) => item.size) : [""];

  return (
    <section className="flex flex-col gap-2 rounded-lg border border-slate/30 bg-white p-4">
      <h2 className="text-lg font-semibold text-navy">Add from products</h2>
      <div className="flex flex-wrap items-end gap-3">
        <Select
          label="Product"
          value={productId}
          onChange={(event) => {
            setProductId(event.target.value);
            setPreview(null);
            setGrid({});
            setProduct(null);
            if (event.target.value) {
              extCall<Product>("ext.products.get", { id: Number(event.target.value) }).then(setProduct).catch(fail);
            }
          }}
        >
          <option value="">Pick a product</option>
          {board.products.map((row) => (
            <option key={row.id} value={String(row.id)}>
              {row.name}
            </option>
          ))}
        </Select>
        {product && product.sizes.length === 0 && product.colors.length === 0 && (
          <TextInput label="Quantity" value={qty} onChange={(event) => setQty(event.target.value)} />
        )}
      </div>
      {product && (product.sizes.length > 0 || product.colors.length > 0) && (
        <table className="text-left">
          <thead>
            <tr>
              <th>Color</th>
              {sizes.map((size) => (
                <th key={size}>{size || "Quantity"}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {colors.map((color) => (
              <tr key={color}>
                <td>{color || "Any"}</td>
                {sizes.map((size) => (
                  <td key={size}>
                    <input
                      aria-label={`${color} ${size}`.trim()}
                      className="w-16 rounded border border-slate/40 px-1"
                      value={grid[`${color}|${size}`] ?? ""}
                      onChange={(event) => setGrid({ ...grid, [`${color}|${size}`]: event.target.value })}
                    />
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {product && (
        <div>
          <Button
            variant="secondary"
            onClick={() => {
              setError("");
              const cells =
                product.sizes.length === 0 && product.colors.length === 0
                  ? [{ size: "", color: "", qty: Number(qty) || 0 }]
                  : Object.entries(grid).map(([key, value]) => {
                      const [color, size] = key.split("|");
                      return { size, color, qty: Number(value) || 0 };
                    });
              extCall<LinesOut>("ext.products.lines", { id: product.id, grid: cells }).then(setPreview).catch(fail);
            }}
          >
            Work out the lines
          </Button>
        </div>
      )}
      {board.collections.length > 0 && (
        <div className="flex flex-wrap items-end gap-3">
          <Select label="Collection" value={collectionId} onChange={(event) => setCollectionId(event.target.value)}>
            <option value="">Pick a collection</option>
            {board.collections.map((item) => (
              <option key={item.id ?? item.name} value={String(item.id)}>
                {item.name}
              </option>
            ))}
          </Select>
          <TextInput label="Sets" value={sets} onChange={(event) => setSets(event.target.value)} />
          <Button
            variant="secondary"
            onClick={() => {
              setError("");
              extCall<LinesOut>("ext.products.collection_lines", { id: Number(collectionId), sets: Number(sets) || 0 }).then(setPreview).catch(fail);
            }}
          >
            Work out the line
          </Button>
        </div>
      )}
      {error && <p className="text-coral">{error}</p>}
      {preview && (
        <div className="flex flex-col gap-1">
          {preview.notes.map((note) => (
            <p key={note} className={preview.underMinimum && note.includes("minimum") ? "text-coral" : ""}>
              {note}
            </p>
          ))}
          <ul>
            {preview.lines.map((line) => (
              <li key={line.label}>
                {line.qty} x {line.label}: cost {money(line.unitCost)}, price {money(line.unitPrice)}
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

export function ProductList({ rows, onOpen }: { rows: ProductRow[]; onOpen: (id: number) => void }) {
  if (rows.length === 0) {
    return <p>No products yet.</p>;
  }
  return (
    <table className="w-full text-left">
      <thead>
        <tr>
          <th>Product</th>
          <th>Category</th>
          <th>Supplier</th>
          <th>Minimum</th>
          <th>From</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((row) => (
          <tr key={row.id} className="border-t border-slate/20">
            <td>
              <button type="button" className="text-navy underline" onClick={() => onOpen(row.id)}>
                {row.name}
              </button>
              {row.closeout ? " (closeout)" : ""}
              {row.apparel ? " (sizes)" : ""}
            </td>
            <td>{row.category}</td>
            <td>{row.supplier}</td>
            <td>{row.minimumQty || ""}</td>
            <td>{row.fromNet === null ? "No prices yet" : money(row.fromNet)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function Products() {
  const [tab, setTab] = useState<"products" | "collections" | "decoration">("products");
  const [decorators, setDecorators] = useState<Decorator[]>([]);
  const [decorator, setDecorator] = useState<Decorator | null>(null);
  const [search, setSearch] = useState("");
  const [board, setBoard] = useState<Board | null>(null);
  const [product, setProduct] = useState<Product | null>(null);
  const [collection, setCollection] = useState<Collection | null>(null);
  const [error, setError] = useState("");
  const fail = (value: unknown) => setError(typeof value === "string" ? value : "That did not work.");

  function load() {
    extCall<Board>("ext.products.board", { search: search || null }).then(setBoard).catch(fail);
    extCall<Decorator[]>("ext.decoration.board").then(setDecorators).catch(fail);
  }
  useEffect(load, [search]);

  if (product) {
    return (
      <ProductForm
        key={product.id ?? "new"}
        product={product}
        error={error}
        onSave={(value) => {
          setError("");
          extCall<Product>("ext.products.save", { product: value }).then(setProduct).catch(fail);
        }}
        onBack={() => {
          setProduct(null);
          setError("");
          load();
        }}
      />
    );
  }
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
  if (collection) {
    return (
      <CollectionForm
        key={collection.id ?? "new"}
        collection={collection}
        products={board?.products ?? []}
        error={error}
        onSave={(value) => {
          setError("");
          extCall<Collection>("ext.products.collection_save", { collection: { ...value, items: value.items.map(({ productId, qty }) => ({ productId, qty })) } })
            .then(setCollection)
            .catch(fail);
        }}
        onBack={() => {
          setCollection(null);
          setError("");
          load();
        }}
      />
    );
  }

  const products = board?.products ?? [];
  const unpriced = products.filter((row) => row.fromNet === null).length;
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone={unpriced > 0 ? "warn" : "ok"}
        status={unpriced > 0 ? `${unpriced} products have no price breaks yet.` : `${products.length} products, ${board?.collections.length ?? 0} collections.`}
        todo="Add a product with the supplier's price breaks, or build a collection."
        then="Quotes add products from here. The total quantity picks the price break, sizes add their upcharge, and under the minimum is named."
      >
        <Button
          onClick={() =>
            tab === "products"
              ? setProduct(BLANK_PRODUCT)
              : tab === "collections"
                ? setCollection({ name: "", price: 0, notes: "", items: [] })
                : setDecorator({ name: "", notes: "", listDate: "", methods: [] })
          }
        >
          {tab === "products" ? "Add a product" : tab === "collections" ? "Add a collection" : "Add a decorator price list"}
        </Button>
      </PageSummary>
      {error && <p className="text-coral">{error}</p>}
      <div className="flex flex-wrap items-end gap-3">
        <div className="flex gap-2" role="tablist">
          {(["products", "collections", "decoration"] as const).map((value) => (
            <button
              key={value}
              type="button"
              role="tab"
              aria-selected={tab === value}
              className={`rounded px-3 py-1 ${tab === value ? "bg-navy text-cream" : "border border-navy text-navy"}`}
              onClick={() => setTab(value)}
            >
              {value === "products" ? "Products" : value === "collections" ? "Collections" : "Decoration"}
            </button>
          ))}
        </div>
        {tab === "products" && <TextInput label="Search" value={search} onChange={(event) => setSearch(event.target.value)} />}
      </div>
      {tab === "decoration" ? (
        <DecoratorList decorators={decorators} onOpen={setDecorator} />
      ) : tab === "products" ? (
        <ProductList rows={products} onOpen={(id) => extCall<Product>("ext.products.get", { id }).then(setProduct).catch(fail)} />
      ) : (board?.collections ?? []).length === 0 ? (
        <p>No collections yet.</p>
      ) : (
        <ul className="flex flex-col gap-1">
          {(board?.collections ?? []).map((item) => (
            <li key={item.id ?? item.name}>
              <button type="button" className="text-navy underline" onClick={() => setCollection(item)}>
                {item.name}
              </button>
              : sells for {money(item.price)}, cost {money(item.cost ?? 0)}
              {item.margin === null || item.margin === undefined ? "" : `, gross margin ${Math.round(item.margin * 100)}%`}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
