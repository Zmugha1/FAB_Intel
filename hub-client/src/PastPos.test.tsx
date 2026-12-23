import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { PastPoTable } from "./PastPos";
import { calendarUrl } from "./links";
import { nextBillDay } from "./Rules";

afterEach(cleanup);

describe("Past purchase orders and calendar links", () => {
  it("lists her past POs", () => {
    render(<PastPoTable rows={[{ number: "SYN-101", date: "2026-11-02", vendor: "SYNTHETIC Mills", customer: "SYNTHETIC Tap", description: "Tees", quantity: "48", amount: 612, status: "Received", inHands: "" }]} />);
    expect(screen.getByText("SYN-101")).toBeTruthy();
    expect(screen.getByText("$612.00")).toBeTruthy();
  });

  it("builds an all-day Google Calendar event and the next billing day", () => {
    const url = new URL(calendarUrl("In hands: INV-0001", "2026-12-31", "SYNTHETIC Buyer"));
    expect(url.host).toBe("calendar.google.com");
    expect(url.searchParams.get("dates")).toBe("20261231/20270101");
    expect(url.searchParams.get("text")).toBe("In hands: INV-0001");
    expect(nextBillDay("2026-12-22", 25)).toBe("2026-12-25");
    expect(nextBillDay("2026-12-22", 5)).toBe("2027-01-05");
    expect(nextBillDay("2026-11-22", 5)).toBe("2026-12-05");
  });
});
