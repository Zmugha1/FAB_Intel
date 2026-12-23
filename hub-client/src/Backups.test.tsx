import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { BackupList, PasswordForm, backupSummary, type BackupBoard } from "./Backups";

afterEach(cleanup);

const board = (over: Partial<BackupBoard> = {}): BackupBoard => ({
  runs: [
    { at: 1_000_000, ok: true, file: "backup-new.hubbak", kb: 1240, message: "", oldPassword: false },
    { at: 900_000, ok: false, file: "", kb: 0, message: "The folder is not there.", oldPassword: false },
    { at: 800_000, ok: true, file: "backup-old.hubbak", kb: 1200, message: "", oldPassword: true },
  ],
  lastGood: 1_000_000,
  passwordSetAt: 850_000,
  hasPassword: true,
  folderSet: true,
  keep: 14,
  ...over,
});

describe("Backups", () => {
  it("says when the last good backup is too old", () => {
    expect(backupSummary(board(), 1_000_000 + 3600).tone).toBe("ok");
    expect(backupSummary(board(), 1_000_000 + 3 * 86_400).status).toContain("3 days ago");
    expect(backupSummary(board({ folderSet: false, runs: [] }), 0).todo).toContain("installer");
  });

  it("marks backups sealed with the old password and shows failures", () => {
    render(<BackupList board={board()} />);
    expect(screen.getByText("Old password")).toBeTruthy();
    expect(screen.getByText("Current password")).toBeTruthy();
    expect(screen.getByText("Did not finish: The folder is not there.")).toBeTruthy();
  });

  it("needs 12 characters typed twice the same", () => {
    const onSave = vi.fn();
    render(<PasswordForm onSave={onSave} />);
    const save = screen.getByRole("button", { name: /Save the new password/ }) as HTMLButtonElement;
    fireEvent.change(screen.getByLabelText("New backup password"), { target: { value: "SYNTHETIC-words-1" } });
    fireEvent.change(screen.getByLabelText("Type it again"), { target: { value: "SYNTHETIC-words-2" } });
    expect(save.disabled).toBe(true);
    fireEvent.change(screen.getByLabelText("Type it again"), { target: { value: "SYNTHETIC-words-1" } });
    expect(save.disabled).toBe(false);
    fireEvent.click(save);
    expect(onSave).toHaveBeenCalledWith("SYNTHETIC-words-1", "SYNTHETIC-words-1");
  });
});
