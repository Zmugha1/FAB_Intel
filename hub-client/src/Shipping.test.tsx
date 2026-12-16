import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { ChargeTable, type ShippingBoard } from "./Shipping";

afterEach(cleanup);

describe("UPS shipping", () => {
  it("lists each tracking number and puts a charge on a job", () => {
    const board: ShippingBoard = {
      charges: [{ id: 3, tracking: "1Z999AA10999999999", invoiceNo: "SYN0001", invoiceDate: "2026-12-16", shipDate: "2026-12-14", shipFrom: "SYNTHETIC Merch", shipTo: "SYNTHETIC Club", service: "Ground", amount: 14.25, invoiceId: null, job: "" }],
      jobs: [{ id: 1, number: "INV-0001", title: "SYNTHETIC opening" }],
      unmatched: 1,
      total: 14.25,
    };
    const onAssign = vi.fn();
    render(<ChargeTable board={board} onAssign={onAssign} />);
    expect(screen.getByText("$14.25")).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Job for 1Z999AA10999999999"), { target: { value: "1" } });
    expect(onAssign).toHaveBeenCalledWith(3, 1);
  });
});
