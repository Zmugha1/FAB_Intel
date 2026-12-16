import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { SalesOrderView, type SalesOrder } from "./SalesOrder";
import { ContractForm, TermsForm } from "./Rules";

afterEach(cleanup);

const order: SalesOrder = {
  number: "INV-0001-SO", invoiceNumber: "INV-0001", title: "SYNTHETIC opening",
  business: { name: "SYNTHETIC Merch", logoMime: "", logo: [] },
  customer: { name: "SYNTHETIC Buyer", company: "SYNTHETIC Tap", email: "", phone: "", address: "", city: "", state: "", zip: "", customerNumber: null },
  inHands: "2027-01-15", lines: [{ label: "SYNTHETIC tee", description: "Navy, 1 color front", qty: 24, unitPrice: 12, total: 288 }],
  subtotal: 288, discount: 0, tax: 14.4, total: 302.4, paid: 0, balance: 302.4,
  terms: ["After an order ships, a restocking fee of 40% applies.", "Payment in full is due before delivery."],
};

describe("Sales order and terms", () => {
  it("prints the lines, the balance due, her terms and the signature lines", () => {
    render(<SalesOrderView order={order} />);
    expect(screen.getByText("INV-0001-SO")).toBeTruthy();
    expect(screen.getByText("Balance due")).toBeTruthy();
    expect(screen.getByText("After an order ships, a restocking fee of 40% applies.")).toBeTruthy();
    expect(screen.getByText("Accepted by (signature)")).toBeTruthy();
  });

  it("saves her restocking fee and flags a value not set", () => {
    const onSave = vi.fn();
    const terms = { restockingPct: "", cancelText: "Fee {restocking}", paymentText: "Pay first.", noticeDays: "30", contractFeePct: "", contractText: "" };
    render(<TermsForm terms={terms} printed={["Fee [restocking fee not set]"]} onSave={onSave} />);
    expect(screen.getByText("Fee [restocking fee not set]").className).toContain("text-coral");
    fireEvent.change(screen.getByLabelText("Restocking fee after an order ships (%)"), { target: { value: "40" } });
    fireEvent.click(screen.getByText("Save my terms"));
    expect(onSave).toHaveBeenCalledWith(expect.objectContaining({ restockingPct: "40" }));
  });

  it("saves a contract with its own notice", () => {
    const onSave = vi.fn();
    render(<ContractForm contract={{ id: null, customer: "", business: "", service: "", monthly: 0, billDay: 1, startOn: "2026-12-01", noticeDays: null, cancelFeePct: null, cancelRequestedOn: "", endsOn: "", notes: "" }} businesses={["SYNTHETIC Merch"]} onSave={onSave} onCancel={vi.fn()} />);
    fireEvent.change(screen.getByLabelText("Customer"), { target: { value: "SYNTHETIC Tap" } });
    fireEvent.change(screen.getByLabelText("Service"), { target: { value: "Hosting" } });
    fireEvent.change(screen.getByLabelText("Monthly amount"), { target: { value: "80" } });
    fireEvent.change(screen.getByLabelText("Notice in days (empty for your default)"), { target: { value: "60" } });
    fireEvent.click(screen.getByText("Save contract"));
    expect(onSave).toHaveBeenCalledWith(expect.objectContaining({ customer: "SYNTHETIC Tap", monthly: 80, noticeDays: 60, cancelFeePct: null }));
  });
});
