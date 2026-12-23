import { useEffect, useState } from "react";
import { Button, PageSummary, Select, TextArea, TextInput, extCall } from "../.hub/crates/hub-app/src/kit";

// Her inbox mail filed on jobs, and mail sent from FAB Intel. A message lands on a job when it names
// the job's invoice, quote or PO number. She files the rest with one pick. Nothing here goes to AI.

export type Mail = {
  id: number;
  connectionId: number;
  direction: "in" | "out";
  fromAddr: string;
  fromName: string;
  toAddrs: string;
  subject: string;
  sentAt: number;
  body: string;
  attachments: string;
  invoiceId: number | null;
  job: string;
  matchedBy: string;
};
export type Sender = { id: number; label: string; address: string };
export type Job = { id: number; label: string };
export type MailBoard = { mail: Mail[]; senders: Sender[]; jobs: Job[] };
type Attach = { name: string; mime: string; data: string };

function when(seconds: number) {
  return seconds ? new Date(seconds * 1000).toLocaleString() : "";
}

export function MailList({ mail, jobs, onAssign }: { mail: Mail[]; jobs?: Job[]; onAssign?: (id: number, job: number | null) => void }) {
  if (mail.length === 0) return <p className="text-sm text-slate">No mail here yet.</p>;
  return (
    <ul className="flex flex-col gap-2">
      {mail.map((m) => (
        <li key={m.id} className="rounded border border-slate/20 p-3">
          <div className="flex flex-wrap items-baseline justify-between gap-2">
            <div>
              <span className="font-medium">{m.subject || "(no subject)"}</span>
              <span className="ml-2 text-sm text-slate">
                {m.direction === "out" ? `Sent to ${m.toAddrs}` : `From ${m.fromName || m.fromAddr}`}. {when(m.sentAt)}
              </span>
            </div>
            {onAssign && jobs && (
              <Select label={`Job for ${m.subject || m.id}`} value={m.invoiceId ?? ""} onChange={(e) => onAssign(m.id, e.target.value ? Number(e.target.value) : null)}>
                <option value="">Not on a job</option>
                {jobs.map((job) => (
                  <option key={job.id} value={job.id}>
                    {job.label}
                  </option>
                ))}
              </Select>
            )}
          </div>
          {m.matchedBy && <div className="text-xs text-slate">Filed by {m.matchedBy}.</div>}
          {m.attachments && <div className="text-xs text-slate">Attached: {m.attachments}</div>}
          <details>
            <summary className="cursor-pointer text-sm text-navy">Read</summary>
            <pre className="whitespace-pre-wrap font-sans text-sm">{m.body}</pre>
          </details>
        </li>
      ))}
    </ul>
  );
}

function readFile(file: File): Promise<Attach> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve({ name: file.name, mime: file.type, data: String(reader.result).split(",")[1] ?? "" });
    reader.onerror = () => reject(new Error(`${file.name} could not be read.`));
    reader.readAsDataURL(file);
  });
}

export function Compose({ senders, to, subject, invoiceId, onSent }: { senders: Sender[]; to?: string; subject?: string; invoiceId?: number | null; onSent: (text: string) => void }) {
  const [from, setFrom] = useState(senders[0]?.id ?? 0);
  const [form, setForm] = useState({ to: to ?? "", cc: "", subject: subject ?? "", body: "" });
  const [files, setFiles] = useState<Attach[]>([]);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  if (senders.length === 0) return <p className="text-sm text-slate">Add an email on Connections to send from FAB Intel.</p>;
  const send = async () => {
    setBusy(true);
    try {
      await extCall("ext.connect.mail_send", { connectionId: from, invoiceId: invoiceId ?? null, mail: { ...form, attachments: files } });
      setForm({ to: to ?? "", cc: "", subject: subject ?? "", body: "" });
      setFiles([]);
      setError("");
      onSent(`Sent to ${form.to}.`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="flex flex-col gap-2 rounded border border-slate/30 p-3">
      <div className="grid gap-2 md:grid-cols-2">
        <Select label="From" value={from} onChange={(e) => setFrom(Number(e.target.value))}>
          {senders.map((s) => (
            <option key={s.id} value={s.id}>
              {s.label} ({s.address})
            </option>
          ))}
        </Select>
        <TextInput label="To" value={form.to} onChange={(e) => setForm({ ...form, to: e.target.value })} />
        <TextInput label="Cc" value={form.cc} onChange={(e) => setForm({ ...form, cc: e.target.value })} />
        <TextInput label="Subject" value={form.subject} onChange={(e) => setForm({ ...form, subject: e.target.value })} />
      </div>
      <TextArea label="Message" rows={6} value={form.body} onChange={(e) => setForm({ ...form, body: e.target.value })} />
      <label className="text-sm text-navy">
        Attach files (save the quote or invoice as PDF from its Print screen first)
        <input
          type="file"
          multiple
          className="block"
          onChange={async (e) => {
            try {
              setFiles(await Promise.all(Array.from(e.target.files ?? []).map(readFile)));
            } catch (reason) {
              setError(String(reason));
            }
          }}
        />
      </label>
      {files.length > 0 && <p className="text-xs text-slate">{files.map((f) => f.name).join(", ")}</p>}
      {error && <p className="text-coral">{error}</p>}
      <div>
        <Button disabled={busy || !form.to || !form.subject} onClick={send}>
          {busy ? "Sending" : "Send"}
        </Button>
      </div>
    </div>
  );
}

/** The mail on one job, for its card on Production. */
export function JobMail({ invoiceId }: { invoiceId: number }) {
  const [data, setData] = useState<{ mail: Mail[]; customerEmail: string; number: string; senders: Sender[]; canSend: boolean } | null>(null);
  const [writing, setWriting] = useState(false);
  const [message, setMessage] = useState("");
  const load = () => extCall<typeof data>("ext.production.mail", { invoiceId }).then(setData).catch((reason) => setMessage(String(reason)));
  useEffect(() => {
    void load();
  }, [invoiceId]);
  if (!data) return message ? <p className="text-sm text-coral">{message}</p> : null;
  return (
    <div className="flex flex-col gap-2">
      <h3 className="font-semibold text-navy">Mail on this job</h3>
      <MailList mail={data.mail} />
      {data.canSend && !writing && (
        <div>
          <Button onClick={() => setWriting(true)}>Email the customer</Button>
        </div>
      )}
      {writing && (
        <Compose
          senders={data.senders}
          to={data.customerEmail}
          subject={data.number}
          invoiceId={invoiceId}
          onSent={(text) => {
            setWriting(false);
            setMessage(text);
            void load();
          }}
        />
      )}
      {message && <p className="text-sm text-slate">{message}</p>}
    </div>
  );
}

export function MailPage() {
  const [board, setBoard] = useState<MailBoard | null>(null);
  const [unfiled, setUnfiled] = useState(false);
  const [search, setSearch] = useState("");
  const [writing, setWriting] = useState(false);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const fail = (reason: unknown) => setError(String(reason));
  const load = () => extCall<MailBoard>("ext.connect.mail_list", { unfiled, search }).then(setBoard).catch(fail);
  useEffect(() => {
    void load();
  }, [unfiled]);
  const notFiled = board?.mail.filter((m) => m.invoiceId === null).length ?? 0;
  return (
    <div className="flex flex-col gap-4">
      <PageSummary
        tone={notFiled > 0 ? "warn" : "ok"}
        status={board ? `${board.mail.length} messages shown. ${notFiled} not on a job.` : "Reading your mail."}
        todo="Pick the job for any message not filed. Write from here or from a job on Production."
        then="Everything about a job sits on its card, for you and your staff."
      />
      <div className="flex flex-wrap items-end gap-2">
        <Button onClick={() => extCall("ext.connect.sync").then(load).catch(fail)}>Check for new mail</Button>
        <Button onClick={() => setUnfiled(!unfiled)}>{unfiled ? "Show all mail" : "Show only mail not on a job"}</Button>
        <TextInput label="Search" value={search} onChange={(e) => setSearch(e.target.value)} onKeyDown={(e) => e.key === "Enter" && void load()} />
        <Button onClick={() => setWriting(!writing)}>{writing ? "Close" : "Write an email"}</Button>
      </div>
      {message && <p className="text-sm text-slate">{message}</p>}
      {error && <p className="text-coral">{error}</p>}
      {writing && board && (
        <Compose
          senders={board.senders}
          onSent={(text) => {
            setWriting(false);
            setMessage(text);
            void load();
          }}
        />
      )}
      {board && <MailList mail={board.mail} jobs={board.jobs} onAssign={(id, job) => extCall<MailBoard>("ext.connect.mail_assign", { id, invoiceId: job, unfiled, search }).then(setBoard).catch(fail)} />}
    </div>
  );
}
