import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { AssignVendors, PoCopyView, type PurchaseOrder } from "./PurchaseOrders";

afterEach(cleanup);

const invoice = {
  id: 1, number: "INV-0001", title: "SYNTHETIC opening",
  lines: [{ label: "SYNTHETIC polo", qty: 48, unitCost: 12.5 }, { label: "Embroidery run", qty: 48, unitCost: 4.75 }],
  purchaseOrders: [],
};

describe("Purchase orders", () => {
  it("makes purchase orders only for lines that name a vendor", () => {
    const onMake = vi.fn();
    render(<AssignVendors invoice={invoice} vendors={["SYNTHETIC Decorator"]} error="" onMake={onMake} onBack={vi.fn()} />);
    fireEvent.change(screen.getByLabelText("Vendor for line 2"), { target: { value: "SYNTHETIC Decorator" } });
    fireEvent.change(screen.getByLabelText("Ship to"), { target: { value: "SYNTHETIC Tap" } });
    fireEvent.click(screen.getByText("Make purchase orders"));
    expect(onMake).toHaveBeenCalledWith([{ line: 1, vendor: "SYNTHETIC Decorator" }], "SYNTHETIC Tap");
  });

  it("a purchase order shows cost only and no customer", () => {
    const po: PurchaseOrder = {
      id: 1, number: "INV-0001-PO1", invoiceNumber: "INV-0001", vendor: "SYNTHETIC Decorator", status: "draft", shipTo: "", notes: "",
      lines: [{ label: "Embroidery run", qty: 48, unitCost: 4 }], cost: 192, createdAt: 0,
    };
    render(<PoCopyView po={po} />);
    expect(screen.getByText("Purchase order INV-0001-PO1")).toBeTruthy();
    expect(screen.getByText("Total $192.00")).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/SYNTHETIC Tap|price/i);
  });
});
