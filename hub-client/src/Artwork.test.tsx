import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { ArtworkFormView, type ArtworkForm } from "./Artwork";

afterEach(cleanup);

const form: ArtworkForm = {
  artwork: { id: 1, title: "Front logo", body: "SYNTHETIC Shop presents the artwork for SYNTHETIC Tap.", imageMime: "image/png", image: [137, 80, 78, 71], acceptedBy: "", acceptedOn: "" },
  business: { name: "SYNTHETIC Shop", logoMime: "", logo: [], address: "1 SYNTHETIC St\nSometown, WI 00000", phone: "(000) 000-0000" },
  customer: { name: "SYNTHETIC Buyer", company: "SYNTHETIC Tap", email: "", phone: "", address: "", city: "", state: "", zip: "", customerNumber: null },
  invoiceNumber: "INV-0001",
};

describe("Artwork acceptance form", () => {
  it("prints her letterhead, her text, the artwork and the signature lines", () => {
    render(<ArtworkFormView form={form} />);
    expect(screen.getByText("SYNTHETIC Shop")).toBeTruthy();
    expect(screen.getByText(/1 SYNTHETIC St, Sometown, WI 00000/)).toBeTruthy();
    expect(screen.getByText("SYNTHETIC Shop presents the artwork for SYNTHETIC Tap.")).toBeTruthy();
    expect(screen.getByAltText("Front logo")).toBeTruthy();
    expect(screen.getByText("Artwork Accepted By (Signature)")).toBeTruthy();
    expect(screen.getByText("Print Name")).toBeTruthy();
  });
});
