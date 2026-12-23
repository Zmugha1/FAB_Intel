import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { ConnectionForm, ConnectionList, InstallChecks, NewFiles, type Board } from "./Connections";

afterEach(cleanup);

const board: Board = {
  connections: [
    { id: 1, kind: "email", label: "SYNTHETIC Titan", settings: { address: "orders@example.com" }, lastRun: 1798588800, lastResult: "3 new messages, 2 filed on jobs.", lastOk: true, secret: { stored: true, prefix: "abcd" } },
    { id: 2, kind: "stripe", label: "SYNTHETIC Stripe", settings: {}, lastRun: 1798588800, lastResult: "Stripe did not accept the key.", lastOk: false, secret: { stored: false, prefix: null } },
    { id: 3, kind: "square", label: "SYNTHETIC Square", settings: {}, lastRun: null, lastResult: "", lastOk: false, secret: { stored: true, prefix: "EAAA" } },
  ],
  presets: [{ id: "titan", label: "Titan (GoDaddy business email)", imapHost: "imap.titan.email", imapPort: 993, smtpHost: "smtp.titan.email", smtpPort: 465 }],
  log: [],
  newFiles: 0,
  paymentsToCheck: 0,
};

describe("Connections", () => {
  it("shows each connection without its key and runs its buttons", () => {
    const onTest = vi.fn();
    const onSync = vi.fn();
    render(<ConnectionList board={board} onTest={onTest} onSync={onSync} onEdit={vi.fn()} onRemove={vi.fn()} />);
    expect(screen.getByText("Saved")).toBeTruthy();
    expect(screen.queryByText(/abcd/)).toBeNull();
    expect(screen.getByText("Missing")).toBeTruthy();
    expect(screen.getByText("Saved (EAAA...)")).toBeTruthy();
    expect(screen.getByText("Stripe did not accept the key.")).toBeTruthy();
    fireEvent.click(screen.getAllByText("Test")[0]);
    fireEvent.click(screen.getAllByText("Sync now")[1]);
    expect(onTest).toHaveBeenCalledWith(1);
    expect(onSync).toHaveBeenCalledWith(2);
  });

  it("fills the mail servers from the service she picks and hides the password", () => {
    const onChange = vi.fn();
    render(<ConnectionForm draft={{ kind: "email", label: "Titan", settings: {}, secret: "" }} presets={board.presets} onChange={onChange} onSave={vi.fn()} onCancel={vi.fn()} />);
    fireEvent.change(screen.getByLabelText("Mail service"), { target: { value: "titan" } });
    expect(onChange).toHaveBeenCalledWith(expect.objectContaining({ settings: expect.objectContaining({ imapHost: "imap.titan.email", smtpPort: 465 }) }));
    expect((screen.getByLabelText("Password (Gmail: app password)") as HTMLInputElement).type).toBe("password");
    expect(screen.getByText(/App passwords/)).toBeTruthy();
  });

  it("imports a new spreadsheet as what she picks and sends other files to the Import page", () => {
    const onImport = vi.fn();
    const files = [
      { id: 5, folder: "FAB Drive", name: "vendors.xlsx", path: "/d/vendors.xlsx", size: 10, modified: 1, status: "new", note: "", sheet: true },
      { id: 6, folder: "FAB Drive", name: "proof.pdf", path: "/d/proof.pdf", size: 10, modified: 1, status: "new", note: "", sheet: false },
    ];
    render(<NewFiles files={files} importAs={["vendors", "ups", "tracker", "purchase orders"]} onImport={onImport} onSkip={vi.fn()} />);
    fireEvent.change(screen.getByLabelText("Import vendors.xlsx as"), { target: { value: "vendors" } });
    fireEvent.click(screen.getByText("Import"));
    expect(onImport).toHaveBeenCalledWith(5, "vendors");
    expect(screen.getByText(/Use it on the Import page/)).toBeTruthy();
  });

  it("lists the install checks with what is still to do", () => {
    render(<InstallChecks checks={[{ step: "OpenAI key", ok: true, detail: "Saved." }, { step: "Backups", ok: false, detail: "No backup in the last 2 days." }]} />);
    expect(screen.getByText("Install checks: 1 of 2 done")).toBeTruthy();
    expect(screen.getByText(/No backup in the last 2 days/)).toBeTruthy();
  });
});
