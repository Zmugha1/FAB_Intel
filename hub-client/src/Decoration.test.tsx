import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { DecoratorForm, DecoratorList } from "./Decoration";

afterEach(cleanup);

describe("Decoration price lists", () => {
  it("builds a method with its fees and run charges", () => {
    const onSave = vi.fn();
    render(<DecoratorForm decorator={{ name: "", notes: "", listDate: "", methods: [] }} error="" onSave={onSave} onBack={vi.fn()} />);
    fireEvent.change(screen.getByLabelText("Decorator"), { target: { value: "SYNTHETIC Stitch Co" } });
    fireEvent.click(screen.getByRole("button", { name: "Add a method" }));
    fireEvent.change(screen.getByLabelText("Method"), { target: { value: "Embroidery" } });
    fireEvent.change(screen.getByLabelText("Priced by"), { target: { value: "stitches_k" } });
    fireEvent.change(screen.getByLabelText("Digitizing price"), { target: { value: "60" } });
    fireEvent.change(screen.getByLabelText("Embroidery run 1 levelUpTo"), { target: { value: "10" } });
    fireEvent.change(screen.getByLabelText("Embroidery run 1 price"), { target: { value: "9.5" } });
    fireEvent.click(screen.getByRole("button", { name: "Save price list" }));
    const saved = onSave.mock.calls[0][0];
    expect(saved.methods[0]).toMatchObject({ name: "Embroidery", levelKind: "stitches_k", digitizingPrice: 60 });
    expect(saved.methods[0].runs[0]).toEqual({ qtyFrom: 1, levelUpTo: 10, cost: 0, price: 9.5 });
  });

  it("lists decorators with their methods and the list date", () => {
    render(
      <DecoratorList
        onOpen={vi.fn()}
        decorators={[{ id: 1, name: "SYNTHETIC Print Shop", notes: "", listDate: "2026-01-01", methods: [{ name: "Screen print" } as never] }]}
      />,
    );
    expect(screen.getByText(/Screen print, list dated 2026-01-01/)).toBeTruthy();
  });
});
