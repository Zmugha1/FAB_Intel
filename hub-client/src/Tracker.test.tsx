import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { TrackerTable, type TrackerBoard, type TrackerRow } from "./Tracker";

afterEach(cleanup);

const row: TrackerRow = {
  source: "imported", invoiceId: null, orderDate: "2026-07-06", jobNo: "#6", client: "SYNTHETIC Club", totalSale: 367.5, salesTax: 0,
  shippingBilled: 100, netRevenue: 367.5, vendor1: "SYNTHETIC Promo", vendor1Cost: 140, vendor2: "", vendor2Cost: 0, decorationType: "Screen Printing",
  decorationFee: 0, digitizingFee: 0, setupFee: 35, lessThanMin: 0, shippingCost: 100, additionalFees: 13.75, feeNotes: "SYNTHETIC fee",
  totalCosts: 288.75, netProfit: 78.75, margin: 0.2143, commission: 26.25,
};
const board = (owner: boolean): TrackerBoard => ({
  rows: [row, { ...row, jobNo: "#7", totalSale: null, netRevenue: null, totalCosts: null, netProfit: null, margin: null, commission: null }],
  totals: { netRevenue: 367.5, totalCosts: 288.75, netProfit: 78.75, margin: 0.2143, jobs: 2, commission: owner ? 26.25 : null },
  owner,
});

describe("Job cost tracker", () => {
  it("shows her columns, her sums and the commission to the owner", () => {
    render(<TrackerTable board={board(true)} />);
    expect(screen.getByText("Job / Order #")).toBeTruthy();
    expect(screen.getByText("Commission")).toBeTruthy();
    expect(screen.getAllByText("21.4%").length).toBeGreaterThan(0);
    expect(screen.getByText("TOTAL / SUMMARY")).toBeTruthy();
  });

  it("leaves the commission column out for staff", () => {
    render(<TrackerTable board={board(false)} />);
    expect(screen.queryByText("Commission")).toBeNull();
    expect(screen.getByText("Net Profit")).toBeTruthy();
  });
});
