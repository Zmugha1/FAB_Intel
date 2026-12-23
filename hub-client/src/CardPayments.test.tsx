import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Waiting, type PaymentsBoard } from "./CardPayments";

afterEach(cleanup);

describe("Card payments", () => {
  it("records a waiting payment on the suggested invoice or sets it aside", () => {
    const board: PaymentsBoard = {
      waiting: [{ id: 4, source: "stripe", sourceId: "ch_2", amount: 45.5, paidOn: "2026-12-20", description: "Payment", payerName: "", payerEmail: "buyer@example.com", status: "new", invoiceId: 2, invoice: "INV-0002", note: "same amount as the balance", connection: "SYNTHETIC Stripe" }],
      recorded: [],
      setAside: [],
      openInvoices: [{ id: 2, label: "INV-0002 SYNTHETIC cap (balance $45.50)" }],
    };
    const onRecord = vi.fn();
    const onSetAside = vi.fn();
    render(<Waiting board={board} onRecord={onRecord} onSetAside={onSetAside} />);
    expect(screen.getByText("$45.50")).toBeTruthy();
    expect(screen.getByText("same amount as the balance")).toBeTruthy();
    fireEvent.click(screen.getByText("Record"));
    expect(onRecord).toHaveBeenCalledWith(4, 2);
    fireEvent.click(screen.getByText("Not an invoice"));
    expect(onSetAside).toHaveBeenCalledWith(4);
  });
});
