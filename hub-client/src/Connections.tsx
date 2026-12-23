import { useEffect, useState } from "react";
import { Button, PageSummary, Select, TextInput, extCall } from "../.hub/crates/hub-app/src/kit";

// Her connected apps: email, Stripe, Square, UPS tracking and synced Drive folders. Each one is
// tested, synced or removed here. Passwords and keys are typed once and stay encrypted on this
// computer; the page only ever shows the first characters.

export type Settings = { address?: string; imapHost?: string; imapPort?: number; smtpHost?: string; smtpPort?: number; clientId?: string; account?: string; path?: string; purpose?: string };
export type Connection = { id: number; kind: string; label: string; settings: Settings; lastRun: number | null; lastResult: string; lastOk: boolean; secret: { stored: boolean; prefix: string | null } };
export type Preset = { id: string; label: string; imapHost: string; imapPort: number; smtpHost: string; smtpPort: number };
export type FileRow = { id: number; folder: string; name: string; path: string; size: number; modified: number; status: string; note: string; sheet: boolean };
export type Board = {
  connections: Connection[];
  presets: Preset[];
  log: { at: number; ok: boolean; outcome: string; label: string }[];
  newFiles: number;
  paymentsToCheck: number;
  result?: { ok: boolean; text: string };
  results?: { label: string; ok: boolean; text: string }[];
};

export const KIND_NAMES: Record<string, string> = { email: "Email", stripe: "Stripe", square: "Square", ups: "UPS tracking", folder: "Synced folder" };

// What she does in each app to connect it. Plain steps, no screenshots.
export const HOW: Record<string, string[]> = {
  email: [
    "Titan: use your Titan email address and its password.",
    "Gmail: turn on 2-Step Verification, then Google Account, Security, App passwords. Make one for FAB Intel and use it here, not the Gmail password.",
  ],
  stripe: ["Stripe Dashboard, Developers, API keys, Create restricted key.", "Set Charges to Read. Leave everything else at None. Copy the key (it starts with rk_)."],
  square: ["Square Developer Console, your application, Credentials, Production access token.", "The token only reads payments here."],
  ups: ["developer.ups.com, sign in with your UPS account, Create Application, add the Tracking product.", "Copy the Client ID and Client Secret, and enter your 6-character UPS account number."],
  folder: ["Install Google Drive for desktop and sign in to each Google account.", "Pick the Drive folder on this computer that holds price sheets, POs or art."],
};

function when(seconds: number | null) {
  return seconds ? new Date(seconds * 1000).toLocaleString() : "Never";
}

export function ConnectionList({ board, onTest, onSync, onEdit, onRemove }: { board: Board; onTest: (id: number) => void; onSync: (id: number) => void; onEdit: (c: Connection) => void; onRemove: (id: number) => void }) {
  if (board.connections.length === 0) return <p className="text-slate">Nothing connected yet. Add your email first.</p>;
  return (
    <table className="w-full text-sm">
      <thead>
        <tr className="text-left text-slate">
          {["Name", "Kind", "Account", "Password or key", "Last run", ""].map((name) => (
            <th key={name} className="px-2 py-1 font-medium">
              {name}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {board.connections.map((c) => (
          <tr key={c.id} className="border-t border-slate/20 align-top">
            <td className="px-2 py-1 font-medium">{c.label}</td>
            <td className="px-2 py-1">{KIND_NAMES[c.kind] ?? c.kind}</td>
            <td className="px-2 py-1">{c.settings.address || c.settings.account || c.settings.path || ""}</td>
            <td className="px-2 py-1">{c.kind === "folder" ? "None needed" : !c.secret.stored ? "Missing" : c.kind === "email" ? "Saved" : `Saved (${c.secret.prefix ?? ""}...)`}</td>
            <td className={`px-2 py-1 ${c.lastOk ? "" : "text-coral"}`}>
              {when(c.lastRun)}
              <div className="text-xs">{c.lastResult}</div>
            </td>
            <td className="px-2 py-1 whitespace-nowrap">
              <div className="flex gap-2">
                <Button onClick={() => onTest(c.id)}>Test</Button>
                <Button onClick={() => onSync(c.id)}>Sync now</Button>
                <Button onClick={() => onEdit(c)}>Edit</Button>
                <Button onClick={() => onRemove(c.id)}>Remove</Button>
              </div>
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

type Draft = { id?: number; kind: string; label: string; settings: Settings; secret: string };

export function ConnectionForm({ draft, presets, onChange, onSave, onCancel }: { draft: Draft; presets: Preset[]; onChange: (d: Draft) => void; onSave: () => void; onCancel: () => void }) {
  const set = (patch: Partial<Settings>) => onChange({ ...draft, settings: { ...draft.settings, ...patch } });
  const secretLabel: Record<string, string> = { email: "Password (Gmail: app password)", stripe: "Restricted key (rk_...)", square: "Access token", ups: "Client Secret" };
  return (
    <div className="flex flex-col gap-3 rounded border border-slate/30 p-4">
      <div className="grid gap-3 md:grid-cols-2">
        <Select label="Kind" value={draft.kind} disabled={draft.id !== undefined} onChange={(e) => onChange({ ...draft, kind: e.target.value, settings: {} })}>
          {Object.entries(KIND_NAMES).map(([id, name]) => (
            <option key={id} value={id}>
              {name}
            </option>
          ))}
        </Select>
        <TextInput label="Name" value={draft.label} placeholder="FAB Gmail" onChange={(e) => onChange({ ...draft, label: e.target.value })} />
      </div>
      {draft.kind === "email" && (
        <div className="grid gap-3 md:grid-cols-2">
          <Select
            label="Mail service"
            value={presets.find((p) => p.imapHost === draft.settings.imapHost)?.id ?? ""}
            onChange={(e) => {
              const p = presets.find((preset) => preset.id === e.target.value);
              if (p) set({ imapHost: p.imapHost, imapPort: p.imapPort, smtpHost: p.smtpHost, smtpPort: p.smtpPort });
            }}
          >
            <option value="">Pick one</option>
            {presets.map((p) => (
              <option key={p.id} value={p.id}>
                {p.label}
              </option>
            ))}
          </Select>
          <TextInput label="Email address" value={draft.settings.address ?? ""} onChange={(e) => set({ address: e.target.value.trim() })} />
        </div>
      )}
      {draft.kind === "ups" && (
        <div className="grid gap-3 md:grid-cols-2">
          <TextInput label="Client ID" value={draft.settings.clientId ?? ""} onChange={(e) => set({ clientId: e.target.value.trim() })} />
          <TextInput label="UPS account number" value={draft.settings.account ?? ""} onChange={(e) => set({ account: e.target.value.trim() })} />
        </div>
      )}
      {draft.kind === "folder" && (
        <div className="grid gap-3 md:grid-cols-2">
          <TextInput label="Folder on this computer" placeholder="G:\My Drive\Price Sheets" value={draft.settings.path ?? ""} onChange={(e) => set({ path: e.target.value })} />
          <TextInput label="What is in it" placeholder="Price sheets" value={draft.settings.purpose ?? ""} onChange={(e) => set({ purpose: e.target.value })} />
        </div>
      )}
      {draft.kind !== "folder" && (
        <TextInput
          label={`${secretLabel[draft.kind]}${draft.id !== undefined ? " (leave empty to keep the saved one)" : ""}`}
          type="password"
          autoComplete="off"
          value={draft.secret}
          onChange={(e) => onChange({ ...draft, secret: e.target.value })}
        />
      )}
      <ol className="list-decimal pl-5 text-sm text-slate">
        {(HOW[draft.kind] ?? []).map((step) => (
          <li key={step}>{step}</li>
        ))}
      </ol>
      <div className="flex gap-2">
        <Button onClick={onSave}>Save</Button>
        <Button onClick={onCancel}>Cancel</Button>
      </div>
    </div>
  );
}

export function NewFiles({ files, importAs, onImport, onSkip }: { files: FileRow[]; importAs: string[]; onImport: (id: number, as: string) => void; onSkip: (id: number) => void }) {
  const [choice, setChoice] = useState<Record<number, string>>({});
  if (files.length === 0) return <p className="text-sm text-slate">No new files in your folders.</p>;
  return (
    <table className="w-full text-sm">
      <tbody>
        {files.map((f) => (
          <tr key={f.id} className="border-t border-slate/20">
            <td className="px-2 py-1">
              <div className="font-medium">{f.name}</div>
              <div className="text-xs text-slate">
                {f.folder}. {f.note}
              </div>
            </td>
            <td className="px-2 py-1">
              {f.sheet ? (
                <div className="flex items-end gap-2">
                  <Select label={`Import ${f.name} as`} value={choice[f.id] ?? ""} onChange={(e) => setChoice({ ...choice, [f.id]: e.target.value })}>
                    <option value="">Pick what it is</option>
                    {importAs.map((a) => (
                      <option key={a} value={a}>
                        {a === "ups" ? "UPS invoice" : a === "tracker" ? "Job cost workbook" : a === "vendors" ? "Vendor list" : "Past purchase orders"}
                      </option>
                    ))}
                  </Select>
                  <Button disabled={!choice[f.id]} onClick={() => onImport(f.id, choice[f.id])}>
                    Import
                  </Button>
                </div>
              ) : (
                <span className="text-slate">Use it on the Import page, or in Artwork.</span>
              )}
            </td>
            <td className="px-2 py-1">
              <Button onClick={() => onSkip(f.id)}>Skip</Button>
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export type Check = { step: string; ok: boolean; detail: string };

/** Install day: each step FAB Intel can see for itself, passed or with what is missing. */
export function InstallChecks({ checks }: { checks: Check[] }) {
  const done = checks.filter((c) => c.ok).length;
  return (
    <details open={done < checks.length}>
      <summary className="cursor-pointer text-lg font-semibold text-navy">
        Install checks: {done} of {checks.length} done
      </summary>
      <ul className="mt-2 flex flex-col gap-1 text-sm">
        {checks.map((c) => (
          <li key={c.step} className={c.ok ? "" : "text-coral"}>
            {c.ok ? "Done" : "To do"}: <span className="font-medium">{c.step}</span>. {c.detail}
          </li>
        ))}
      </ul>
    </details>
  );
}

export function Connections() {
  const [board, setBoard] = useState<Board | null>(null);
  const [files, setFiles] = useState<{ files: FileRow[]; importAs: string[] }>({ files: [], importAs: [] });
  const [draft, setDraft] = useState<Draft | null>(null);
  const [checks, setChecks] = useState<Check[]>([]);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const fail = (reason: unknown) => setError(String(reason));
  const loadFiles = () => extCall<{ files: FileRow[]; importAs: string[] }>("ext.connect.files").then(setFiles).catch(fail);
  const take = (next: Board) => {
    setBoard(next);
    setError("");
    if (next.result) setMessage(next.result.text);
    if (next.results) setMessage(next.results.map((r) => `${r.label}: ${r.text}`).join(" "));
    void loadFiles();
    extCall<{ checks: Check[] }>("ext.connect.checks")
      .then((r) => setChecks(r.checks))
      .catch(() => undefined);
  };
  useEffect(() => {
    extCall<Board>("ext.connect.board").then(take).catch(fail);
  }, []);
  const save = () => {
    if (!draft) return;
    extCall<Board>("ext.connect.save", { id: draft.id ?? null, kind: draft.kind, label: draft.label, settings: draft.settings, secret: draft.secret })
      .then((next) => {
        take(next);
        setDraft(null);
        setMessage("Saved. Press Test to check it.");
      })
      .catch(fail);
  };
  const broken = board?.connections.filter((c) => c.lastRun && !c.lastOk).length ?? 0;
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone={broken > 0 ? "warn" : "ok"}
        status={board ? `${board.connections.length} connected. ${broken} need attention. ${board.newFiles} new files, ${board.paymentsToCheck} card payments to check.` : "Reading your connections."}
        todo="Add each app once. Test it. Sync now reads what is new; FAB Intel also syncs when you open the Morning Brief."
        then="Mail lands on its job, payments that name an invoice are recorded, and UPS status shows on deliveries."
      />
      <div className="flex flex-wrap gap-2">
        <Button onClick={() => setDraft({ kind: "email", label: "", settings: {}, secret: "" })}>Add a connection</Button>
        <Button onClick={() => extCall<Board>("ext.connect.sync").then(take).catch(fail)}>Sync everything now</Button>
      </div>
      {checks.length > 0 && <InstallChecks checks={checks} />}
      {message && <p className="text-sm text-slate">{message}</p>}
      {error && <p className="text-coral">{error}</p>}
      {draft && board && <ConnectionForm draft={draft} presets={board.presets} onChange={setDraft} onSave={save} onCancel={() => setDraft(null)} />}
      {board && (
        <ConnectionList
          board={board}
          onTest={(id) => extCall<Board>("ext.connect.test", { id }).then(take).catch(fail)}
          onSync={(id) => extCall<Board>("ext.connect.sync", { id }).then(take).catch(fail)}
          onEdit={(c) => setDraft({ id: c.id, kind: c.kind, label: c.label, settings: c.settings, secret: "" })}
          onRemove={(id) => extCall<Board>("ext.connect.remove", { id }).then(take).catch(fail)}
        />
      )}
      <h2 className="text-lg font-semibold text-navy">New files in your folders</h2>
      <NewFiles
        files={files.files}
        importAs={files.importAs}
        onImport={(id, as) =>
          extCall<{ files: FileRow[]; importAs: string[]; imported: string }>("ext.connect.file_import", { id, as })
            .then((next) => {
              setFiles(next);
              setMessage(`Imported ${next.imported}.`);
            })
            .catch(fail)
        }
        onSkip={(id) => extCall<{ files: FileRow[]; importAs: string[] }>("ext.connect.file_skip", { id }).then(setFiles).catch(fail)}
      />
      {board && board.log.length > 0 && (
        <details>
          <summary className="cursor-pointer text-sm text-slate">Every run</summary>
          <ul className="text-sm">
            {board.log.map((line, n) => (
              <li key={n} className={line.ok ? "" : "text-coral"}>
                {when(line.at)}. {line.label}: {line.outcome}
              </li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}
