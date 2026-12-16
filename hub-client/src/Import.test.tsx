import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { KeySettings, QuotePreview, RoutesTable, type DraftQuote } from "./Import";

afterEach(cleanup);

const draft: DraftQuote = {
  title: "Pens", customerName: "SYNTHETIC Buyer", customerCompany: "SYNTHETIC Tap", customerEmail: "", number: "1234567", issued: "2026-12-01",
  lines: [
    { label: "SYNTHETIC Pen", description: "Blue ink", qty: 500, unitPrice: 0.39, optional: false },
    { label: "SYNTHETIC Rush", description: "", qty: 1, unitPrice: 25, optional: true },
  ],
  taxLabel: "Wisconsin (5%)", subtotal: 195, tax: 9.75, total: 204.75,
};

describe("Import", () => {
  it("saves the key once and shows only its first characters after", () => {
    const onSave = vi.fn();
    render(<KeySettings settings={{ keyStored: true, keyPrefix: "sk-SYN", model: "gpt-6-luna", defaultModel: "gpt-6-luna" }} onSave={onSave} onRemove={vi.fn()} onModel={vi.fn()} />);
    expect(screen.getByText(/A key is saved on this computer \(sk-SYN\.\.\.\)/)).toBeTruthy();
    fireEvent.change(screen.getByLabelText("OpenAI key"), { target: { value: "sk-SYNTHETIC" } });
    fireEvent.click(screen.getByText("Save key"));
    expect(onSave).toHaveBeenCalledWith("sk-SYNTHETIC");
    expect((screen.getByLabelText("OpenAI key") as HTMLInputElement).value).toBe("");
  });

  it("checks the lines against the quote's subtotal, leaves options out, and matches the contact", () => {
    const onCreate = vi.fn();
    render(<QuotePreview read={{ kind: "quote", draft, sent: "Quote for [COMPANY_1]", replaced: 1 }} contacts={[{ id: 4, name: "SYNTHETIC Buyer", company: "SYNTHETIC Tap" }]} onCreate={onCreate} />);
    expect(screen.getByText(/Lines add to \$195\.00/)).toBeTruthy();
    expect(screen.getByText("Quote for [COMPANY_1]")).toBeTruthy();
    fireEvent.click(screen.getByText("Create the draft quote"));
    expect(onCreate).toHaveBeenCalledWith(4, expect.objectContaining({ title: "Pens" }));
  });
  it("says where each task runs and what leaves the computer", () => {
    render(<RoutesTable routes={[
      { task: "Read a receipt photo", page: "Expenses", dataClass: "Private", route: "local", leavesComputer: "Nothing" },
      { task: "Make an artwork concept", page: "Production", dataClass: "Creative", route: "openAiPicture", leavesComputer: "The written description. No file." },
    ]} />);
    expect(screen.getByText("Local model on this computer")).toBeTruthy();
    expect(screen.getByText("Your OpenAI account, picture from a description")).toBeTruthy();
  });
});
