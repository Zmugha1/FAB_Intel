import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { ExpenseForm, PayableForm, type Expense } from "./Spend";

afterEach(cleanup);

const expense: Expense = { id: null, spentOn: "2026-12-10", place: "", amount: 0, category: "", business: "", metWith: "", purpose: "", paidPersonally: false, repaidOn: "" };

describe("Expenses and payments owed", () => {
  it("saves an expense paid personally", () => {
    const onSave = vi.fn();
    render(<ExpenseForm expense={expense} categories={["Meals and meetings"]} businesses={["SYNTHETIC Merch"]} onSave={onSave} onRead={vi.fn()} onCancel={vi.fn()} />);
    fireEvent.change(screen.getByLabelText("Place"), { target: { value: "SYNTHETIC Cafe" } });
    fireEvent.change(screen.getByLabelText("Amount"), { target: { value: "42.50" } });
    fireEvent.click(screen.getByLabelText(/I paid this personally/));
    fireEvent.click(screen.getByText("Save expense"));
    expect(onSave).toHaveBeenCalledWith(expect.objectContaining({ place: "SYNTHETIC Cafe", amount: 42.5, paidPersonally: true }), null);
  });

  it("saves a payment owed with its due date", () => {
    const onSave = vi.fn();
    render(<PayableForm payable={{ id: null, payee: "", what: "", amount: 0, dueOn: "", paidOn: "", note: "" }} onSave={onSave} onCancel={vi.fn()} />);
    fireEvent.change(screen.getByLabelText("Owed to"), { target: { value: "SYNTHETIC Movers" } });
    fireEvent.change(screen.getByLabelText("Amount owed"), { target: { value: "300" } });
    fireEvent.change(screen.getByLabelText("Due (YYYY-MM-DD)"), { target: { value: "2026-12-20" } });
    fireEvent.click(screen.getByText("Save payment owed"));
    expect(onSave).toHaveBeenCalledWith(expect.objectContaining({ payee: "SYNTHETIC Movers", amount: 300, dueOn: "2026-12-20" }));
  });
});
