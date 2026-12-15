import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { PresentationCopyView, type PresentationCopy } from "./Presentations";

afterEach(cleanup);

const customer = { name: "SYNTHETIC Buyer", company: "SYNTHETIC Tap", email: "", phone: "", address: "", city: "Springfield", state: "WI", zip: "", customerNumber: "C-0001" };

describe("Presentations", () => {
  it("the presentation shows the details a customer may see and says it is not a quote", () => {
    const copy: PresentationCopy = {
      number: "P-0001", title: "SYNTHETIC ideas", createdAt: 0, business: null, customer, notes: "",
      items: [{
        product: { name: "SYNTHETIC coaster", category: "", description: "SYNTHETIC absorbent", imprint: "1 color", productionDays: 15, shipsFrom: "Springfield", madeInUsa: true, safety: "", sizes: [], colors: ["White"] },
        qty: 250, price: 0.75, note: "",
      }],
    };
    render(<PresentationCopyView copy={copy} />);
    expect(screen.getByText("$0.75 each for 250")).toBeTruthy();
    expect(screen.getByText("Production: 15 business days")).toBeTruthy();
    expect(screen.getByText("Made in USA")).toBeTruthy();
    expect(screen.getByText("This is a presentation of ideas, not a quote.")).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/supplier|cost/i);
  });
});
