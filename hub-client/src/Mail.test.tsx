import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { MailList, type Mail } from "./Mail";

afterEach(cleanup);

const mail: Mail[] = [
  { id: 1, connectionId: 1, direction: "in", fromAddr: "vendor@example.com", fromName: "SYNTHETIC Vendor", toAddrs: "", subject: "Proof for INV-0001", sentAt: 1798588800, body: "Attached.", attachments: "proof.pdf", invoiceId: 1, job: "INV-0001 SYNTHETIC opening", matchedBy: "INV-0001 in the subject" },
  { id: 2, connectionId: 1, direction: "in", fromAddr: "stranger@example.com", fromName: "", toAddrs: "", subject: "Hello", sentAt: 1798588800, body: "", attachments: "", invoiceId: null, job: "", matchedBy: "" },
];

describe("Mail", () => {
  it("says why a message is on its job and files the rest", () => {
    const onAssign = vi.fn();
    render(<MailList mail={mail} jobs={[{ id: 1, label: "INV-0001 SYNTHETIC opening" }]} onAssign={onAssign} />);
    expect(screen.getByText("Filed by INV-0001 in the subject.")).toBeTruthy();
    expect(screen.getByText("Attached: proof.pdf")).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Job for Hello"), { target: { value: "1" } });
    expect(onAssign).toHaveBeenCalledWith(2, 1);
  });
});
