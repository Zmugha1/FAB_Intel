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

  it("a purchase order prints in her layout at cost, with no customer", () => {
    const vendor = { name: "SYNTHETIC Decorator", address: "1 SYNTHETIC Cir\nSometown, IN 00000", phone: "(000) 000-0000", phone2: "", email: "", customerNo: "", shipVia: "Ground", fob: "", shippingTerms: "", payment: "CC", notes: "" };
    const po: PurchaseOrder = {
      id: 1, number: "INV-0001-PO1", invoiceNumber: "INV-0001", vendor: "SYNTHETIC Decorator", status: "draft", shipTo: "", notes: "",
      lines: [{ label: "Embroidery run", qty: 48, unitCost: 4, itemNo: "Custom", description: "Left chest, 6k stitches" }], cost: 192, createdAt: 0,
      shipVia: "Ground", fob: "", shippingTerms: "", payment: "CC", deliveryDate: "ASAP", remarks: "Please call with any questions.",
      tax: 0, shipping: 10, other: 0, total: 202, authorizedBy: "SYNTHETIC Owner", vendorDetail: vendor,
      billTo: { attn: "SYNTHETIC Owner", name: "SYNTHETIC Merch", address: "1 SYNTHETIC St", phone: "", email: "" },
    };
    render(<PoCopyView po={po} />);
    expect(screen.getByText("PURCHASE ORDER")).toBeTruthy();
    expect(screen.getByText("INV-0001-PO1")).toBeTruthy();
    expect(screen.getByText("Left chest, 6k stitches")).toBeTruthy();
    expect(screen.getByText("$202.00")).toBeTruthy();
    expect(screen.getAllByText("ATTN: SYNTHETIC Owner").length).toBe(2);
    expect(screen.getByText("ASAP")).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/SYNTHETIC Tap|SYNTHETIC Buyer/);
  });
});
