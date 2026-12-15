import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { BLANK_PRODUCT, ProductForm, ProductList } from "./Products";

afterEach(cleanup);

describe("Products", () => {
  it("lists products with their minimum and lowest cost, and says when prices are missing", () => {
    render(
      <ProductList
        onOpen={vi.fn()}
        rows={[
          { id: 1, name: "SYNTHETIC coaster", category: "Coasters", supplier: "SYNTHETIC Supplier", minimumQty: 1200, fromNet: 0.25, closeout: false, apparel: false },
          { id: 2, name: "SYNTHETIC polo", category: "Apparel", supplier: "", minimumQty: 0, fromNet: null, closeout: true, apparel: true },
        ]}
      />,
    );
    expect(screen.getByText("$0.25")).toBeTruthy();
    expect(screen.getByText("No prices yet")).toBeTruthy();
    expect(screen.getByText(/\(closeout\) \(sizes\)/)).toBeTruthy();
  });

  it("saves breaks, one-click apparel sizes and colors split by commas", () => {
    const onSave = vi.fn();
    render(<ProductForm product={BLANK_PRODUCT} error="" onSave={onSave} onBack={vi.fn()} />);
    fireEvent.change(screen.getByLabelText("Product name"), { target: { value: "SYNTHETIC polo" } });
    fireEvent.change(screen.getByLabelText("Break 1 from quantity"), { target: { value: "12" } });
    fireEvent.change(screen.getByLabelText("Break 1 net cost"), { target: { value: "14" } });
    fireEvent.click(screen.getByRole("button", { name: "Use XS to 4XL" }));
    fireEvent.change(screen.getByLabelText("Colors, separated by commas"), { target: { value: "Navy, , Black " } });
    fireEvent.click(screen.getByRole("button", { name: "Save product" }));
    const saved = onSave.mock.calls[0][0];
    expect(saved.name).toBe("SYNTHETIC polo");
    expect(saved.breaks[0]).toEqual({ qtyFrom: 12, net: 14, retail: 0 });
    expect(saved.sizes.map((size: { size: string }) => size.size)).toEqual(["XS", "S", "M", "L", "XL", "2XL", "3XL", "4XL"]);
    expect(saved.colors).toEqual(["Navy", "Black"]);
  });
});
