import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { BriefList, startBackgroundSync, syncDue, type BriefView } from "./Brief";

afterEach(cleanup);

const brief: BriefView = {
  date: "2026-12-15",
  openQuotes: 4785,
  posInMotion: 1,
  receivables: 100,
  lateJobs: 0,
  items: [
    { tone: "warn", title: "Approve quote Q-0001, SYNTHETIC Tap", detail: "$3,920.00 total. Waiting for approval.", go: "quotes" },
    { tone: "hold", title: "Confirm INV-0001-PO1 with SYNTHETIC Vendor", detail: "Sent 2 days ago, not confirmed yet.", go: "ext.orders.board" },
  ],
};

describe("Morning Brief", () => {
  it("counts today's lines, shows the totals and opens the page a line names", () => {
    const onOpen = vi.fn();
    render(<BriefList brief={brief} onOpen={onOpen} />);
    expect(screen.getByText(/2 things today/)).toBeTruthy();
    expect(screen.getByText("$4,785.00")).toBeTruthy();
    fireEvent.click(screen.getByText("Confirm INV-0001-PO1 with SYNTHETIC Vendor"));
    expect(onOpen).toHaveBeenCalledWith("ext.orders.board");
  });
});

describe("Background sync", () => {
  it("syncs at most every 15 minutes and retries when a call is refused", async () => {
    window.localStorage.clear();
    const refused = vi.fn(() => Promise.reject(new Error("not allowed")));
    const stopRefused = startBackgroundSync(refused, 60_000);
    await Promise.resolve();
    stopRefused();
    expect(refused).toHaveBeenCalledWith("ext.connect.sync");
    expect(syncDue()).toBe(true);
    const ok = vi.fn(() => Promise.resolve({}));
    const stop = startBackgroundSync(ok, 60_000);
    await new Promise((resolve) => setTimeout(resolve, 0));
    stop();
    expect(ok).toHaveBeenCalledTimes(1);
    expect(syncDue()).toBe(false);
    const again = vi.fn(() => Promise.resolve({}));
    startBackgroundSync(again, 60_000)();
    expect(again).not.toHaveBeenCalled();
  });
});
