import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { DeliveryCopyView, JobDetail, ProductionColumns, type Board, type Card, type DeliveryCopy, type Job } from "./Production";

afterEach(cleanup);

const card: Card = {
  invoiceId: 1, number: "INV-0001", customer: "SYNTHETIC Tap", title: "SYNTHETIC opening", stage: "Ordered", inHands: "2027-03-03",
  late: true, openPos: 1, issues: 0, delivered: false, closed: false,
};
const job: Job = {
  card,
  stages: ["Art approval", "Ordered", "Delivered"],
  purchaseOrders: [{ po: { id: 7, number: "INV-0001-PO1", vendor: "SYNTHETIC Supplier", status: "sent", lines: [{ label: "SYNTHETIC polo", qty: 48, unitCost: 12.5 }], cost: 600 }, receipts: [] }],
  deliveries: [],
  cost: { price: 1224, pricedCost: 828, poCost: 600, otherLineCost: 228, extraCosts: [["Freight", 25]], actualCost: 853, grossProfit: 371, grossMargin: 0.303, },
  events: [],
};

function detail(overrides: Partial<Parameters<typeof JobDetail>[0]> = {}) {
  const props = {
    job, deliveryHow: ["hand delivered", "shipped", "picked up"], error: "",
    onMove: vi.fn(), onInHands: vi.fn(), onReceive: vi.fn(), onDeliver: vi.fn(), onDeliveryCopy: vi.fn(), onAddCost: vi.fn(), onClose: vi.fn(), onBack: vi.fn(),
    ...overrides,
  };
  render(<JobDetail {...props} />);
  return props;
}

describe("Production", () => {
  it("shows one column per step with each job on its step, and marks a late job", () => {
    const board: Board = { cards: [card], stages: ["Art approval", "Ordered", "Delivered"], deliveryHow: [], defaultStages: false };
    render(<ProductionColumns board={board} onOpen={vi.fn()} />);
    expect(within(screen.getByLabelText("Ordered")).getByText("INV-0001")).toBeTruthy();
    expect(within(screen.getByLabelText("Art approval")).queryByText("INV-0001")).toBeNull();
    expect(screen.getByText("In hands 2027-03-03, late")).toBeTruthy();
  });

  it("receives a purchase order line as good, short and damaged", () => {
    const onReceive = vi.fn();
    detail({ onReceive });
    fireEvent.click(screen.getByText("Receive INV-0001-PO1"));
    fireEvent.change(screen.getByLabelText("SYNTHETIC polo good"), { target: { value: "46" } });
    fireEvent.change(screen.getByLabelText("SYNTHETIC polo damaged"), { target: { value: "2" } });
    fireEvent.click(screen.getByText("Record what came in"));
    expect(onReceive).toHaveBeenCalledWith(7, [{ line: 0, good: 46, short: 0, damaged: 2 }], "", expect.any(String));
  });

  it("moves a job to one of the owner's steps", () => {
    const onMove = vi.fn();
    detail({ onMove });
    fireEvent.change(screen.getByLabelText("Step"), { target: { value: "Delivered" } });
    fireEvent.click(screen.getByText("Move"));
    expect(onMove).toHaveBeenCalledWith("Delivered", "");
  });

  it("shows job cost with the real cost and a closed job offers no changes", () => {
    detail({ job: { ...job, card: { ...card, closed: true, late: false } } });
    expect(within(screen.getByLabelText("Job cost")).getByText("$853.00")).toBeTruthy();
    expect(screen.getByText("Freight")).toBeTruthy();
    expect(screen.queryByText("Close the job")).toBeNull();
    expect(screen.queryByText("Move")).toBeNull();
  });

  it("the delivery receipt lists items and no price", () => {
    const copy: DeliveryCopy = {
      number: "INV-0001-D1", invoiceNumber: "INV-0001", title: "SYNTHETIC opening", business: null,
      customer: { name: "SYNTHETIC Buyer", company: "SYNTHETIC Tap", email: "", phone: "", address: "", city: "", state: "", zip: "", customerNumber: null },
      deliveredOn: "2027-03-05", how: "hand delivered", tracking: "", receivedBy: "", note: "", items: [["SYNTHETIC polo", 48]],
    };
    render(<DeliveryCopyView copy={copy} />);
    expect(screen.getByText("Delivery receipt INV-0001-D1")).toBeTruthy();
    expect(screen.getByText("SYNTHETIC polo")).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/\$|cost|price/i);
  });
});

describe("localDay", () => {
  it("is the date on this computer", async () => {
    const { localDay } = await import("./Production");
    expect(localDay(new Date(2026, 11, 15, 21, 30))).toBe("2026-12-15");
  });
});
