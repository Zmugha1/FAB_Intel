import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { VendorForm, VendorTable, type Vendor } from "./Vendors";

afterEach(cleanup);

const vendor: Vendor = {
  name: "SYNTHETIC Wear", address: "1 SYNTHETIC Way", phone: "(000) 000-0001", phone2: "", email: "", customerNo: "", shipVia: "Ground", fob: "", shippingTerms: "",
  payment: "", notes: "", website: "synthetic.example", contact: "SYNTHETIC Rep", products: "Tees", usWarehouse: "Yes", decorationType: "Screen print", asiNumber: "123456",
};

describe("Vendors", () => {
  it("lists her columns and opens a vendor", () => {
    const onOpen = vi.fn();
    render(<VendorTable vendors={[vendor]} onOpen={onOpen} />);
    expect(screen.getByText("US warehouse")).toBeTruthy();
    expect(screen.getByText("Screen print")).toBeTruthy();
    fireEvent.click(screen.getByText("SYNTHETIC Wear"));
    expect(onOpen).toHaveBeenCalledWith(vendor);
  });

  it("saves an edited vendor", () => {
    const onSave = vi.fn();
    render(<VendorForm vendor={vendor} onSave={onSave} onCancel={vi.fn()} />);
    fireEvent.change(screen.getByLabelText("ASI number"), { target: { value: "654321" } });
    fireEvent.click(screen.getByText("Save vendor"));
    expect(onSave).toHaveBeenCalledWith(expect.objectContaining({ asiNumber: "654321", shipVia: "Ground" }));
  });
});
