import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { GuideView } from "./Guide";
import { HELP } from "./help";
import { StepsEditor } from "./Production";
import { fireEvent } from "@testing-library/react";
import { vi } from "vitest";

afterEach(cleanup);

describe("How to use FAB Intel", () => {
  it("shows the owner every part, with the databases and commonsku", () => {
    render(<GuideView owner />);
    expect(screen.getByText("6. Your three databases")).toBeTruthy();
    expect(screen.getByText("7. Your backups")).toBeTruthy();
    expect(screen.getByText(/Lost it\?/)).toBeTruthy();
    expect(screen.getByText("8. Your AI and data policy")).toBeTruthy();
    expect(screen.getByText("9. Managed intelligence telemetry")).toBeTruthy();
    expect(screen.getByText("10. How FAB Intel covers what commonsku does")).toBeTruthy();
    expect(screen.getByText(/Card Payments/, { selector: "button" })).toBeTruthy();
    expect(screen.queryByText("Your first day, Lauren")).toBeNull();
  });

  it("gives staff their first day and no owner pages", () => {
    render(<GuideView owner={false} />);
    expect(screen.getByText("Your first day, Lauren")).toBeTruthy();
    expect(screen.queryByText("Card Payments", { selector: "button" })).toBeNull();
    expect(screen.getByText(/You accept it the first time you sign in/)).toBeTruthy();
    expect(screen.queryByText(/Managed intelligence telemetry/)).toBeNull();
    expect(screen.getByText("9. How FAB Intel covers what commonsku does")).toBeTruthy();
  });

  it("has help for every page in the menu", () => {
    const menu = ["ext.brief.board", "customers", "ext.connect.mail", "ext.presentations.board", "quotes", "ext.orders.board", "invoices", "ext.connect.payments", "ext.spend.board", "ext.spend.rules", "ext.production.board", "ext.production.tracker", "ext.production.shipping", "ext.products.board", "ext.decoration.board", "ext.orders.vendors", "ext.pricing.quote_check", "roi", "dashboard", "desk", "wiki", "review", "ext.brief.guide", "answers", "users", "ext.import.board", "ext.connect.board", "ext.connect.backups", "telemetry", "documents"];
    expect(menu.filter((id) => !HELP[id])).toEqual([]);
  });

  it("lets the owner set her production steps", () => {
    const onSave = vi.fn();
    render(<StepsEditor stages={["Art approval", "Ordered"]} starting onSave={onSave} />);
    expect(screen.getByText(/These are the starting steps/)).toBeTruthy();
    fireEvent.click(screen.getByText("Edit steps"));
    fireEvent.change(screen.getByLabelText("Your steps, in order, separated by commas"), { target: { value: "Proof, Order, Ship" } });
    fireEvent.click(screen.getByText("Save steps"));
    expect(onSave).toHaveBeenCalledWith("Proof, Order, Ship");
  });
});
