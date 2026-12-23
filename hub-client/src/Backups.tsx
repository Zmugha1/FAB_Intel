import { useEffect, useState } from "react";
import { Button, PageSummary, TextInput, extCall } from "../.hub/crates/hub-app/src/kit";

// Her backups: every run, a backup now, and a new backup password when the old one is lost.
// Backups run at 12:30 and 18:30 while her Windows account is signed in on the office computer.

export type BackupRow = { at: number; ok: boolean; file: string; kb: number; message: string; oldPassword: boolean };
export type BackupBoard = {
  runs: BackupRow[];
  lastGood: number | null;
  passwordSetAt: number | null;
  hasPassword: boolean;
  folderSet: boolean;
  keep: number;
  result?: { ok: boolean; text: string };
};

const DAY = 86_400;

function when(seconds: number | null) {
  return seconds ? new Date(seconds * 1000).toLocaleString() : "Never";
}

export function backupSummary(board: BackupBoard, now: number): { tone: "ok" | "warn"; status: string; todo: string } {
  if (!board.folderSet) return { tone: "warn", status: "No backup has run yet.", todo: "The installer sets the backup folder and runs the first backup. Ask Dr. Data." };
  if (!board.lastGood) return { tone: "warn", status: "No backup has finished yet.", todo: "Read the error below, then Back up now." };
  const days = (now - board.lastGood) / DAY;
  if (days > 2) return { tone: "warn", status: `The last good backup was ${Math.floor(days)} days ago.`, todo: "Check the office computer is on and signed in, then Back up now." };
  return { tone: "ok", status: `The last good backup was ${when(board.lastGood)}.`, todo: "Nothing to do. Backups run twice a day." };
}

export function BackupList({ board }: { board: BackupBoard }) {
  if (board.runs.length === 0) return <p>No backups yet.</p>;
  return (
    <table className="w-full text-sm">
      <thead>
        <tr className="text-left">
          <th className="py-1">When</th>
          <th>Result</th>
          <th>Size</th>
          <th>Password</th>
        </tr>
      </thead>
      <tbody>
        {board.runs.map((run) => (
          <tr key={`${run.at}-${run.file}`} className="border-t border-slate/30">
            <td className="py-1">{when(run.at)}</td>
            <td>{run.ok ? "Done" : `Did not finish: ${run.message}`}</td>
            <td className="tabular-nums">{run.ok ? `${run.kb} KB` : ""}</td>
            <td>{run.ok ? (run.oldPassword ? "Old password" : "Current password") : ""}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function PasswordForm({ onSave }: { onSave: (password: string, again: string) => void }) {
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const short = password.length < 12;
  return (
    <form
      className="max-w-md space-y-2"
      onSubmit={(event) => {
        event.preventDefault();
        onSave(password, again);
        setPassword("");
        setAgain("");
      }}
    >
      <TextInput label="New backup password" type="password" autoComplete="new-password" value={password} onChange={(event) => setPassword(event.target.value)} hint="12 characters or more" />
      <TextInput label="Type it again" type="password" autoComplete="new-password" value={again} onChange={(event) => setAgain(event.target.value)} />
      <Button type="submit" disabled={short || password !== again} reason={short ? "12 characters or more." : password !== again ? "The two do not match yet." : undefined}>
        Save the new password and back up
      </Button>
    </form>
  );
}

export function Backups() {
  const [board, setBoard] = useState<BackupBoard | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [reset, setReset] = useState(false);
  useEffect(() => {
    extCall<BackupBoard>("ext.connect.backups").then(setBoard).catch((reason) => setError(String(reason)));
  }, []);
  const call = (name: string, input: Record<string, unknown> = {}) => {
    setBusy(true);
    setError("");
    extCall<BackupBoard>(name, input)
      .then((next) => {
        setBoard(next);
        setReset(false);
      })
      .catch((reason) => setError(String(reason)))
      .finally(() => setBusy(false));
  };
  if (!board) return <p>{error || "Loading backups."}</p>;
  const summary = backupSummary(board, Date.now() / 1000);
  return (
    <section className="flex max-w-4xl flex-col gap-4">
      <PageSummary tone={summary.tone} status={summary.status} todo={summary.todo} />
      {board.result && <p role="status">{board.result.text}</p>}
      {error && <p role="alert">{error}</p>}
      <div className="flex flex-wrap gap-2">
        <Button onClick={() => call("ext.connect.backup_now")} disabled={busy || !board.folderSet}>
          {busy ? "Working" : "Back up now"}
        </Button>
        <Button variant="secondary" onClick={() => setReset(!reset)}>
          {reset ? "Cancel" : "Lost the backup password?"}
        </Button>
      </div>
      {reset && (
        <div className="rounded-lg border border-slate bg-white p-4">
          <p className="mb-2">
            Set a new backup password. A fresh backup is made with it straight away. Backups made before keep the old password: they open only with it, and they leave the folder as new ones come in ({board.keep} are kept).
          </p>
          <PasswordForm onSave={(password, again) => call("ext.connect.backup_password", { password, again })} />
        </div>
      )}
      <h2 className="text-xl">Backups</h2>
      <BackupList board={board} />
      <p className="text-sm text-slate">Backup password last set: {when(board.passwordSetAt)}. Write it down and keep it away from this computer. Dr. Data cannot open a backup without it.</p>
    </section>
  );
}
