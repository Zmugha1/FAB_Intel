import { useEffect, useMemo, useState } from "react";
import { Button, CopyOverlay, TextArea, TextInput, extCall, type DocBusiness, type DocParty } from "../.hub/crates/hub-app/src/kit";
import { localDay } from "./Production";

// Artwork acceptance (the owner's Artwork Acceptance Form). Add the final artwork to a job, print
// the form on her letterhead with her standard text, and record who accepted it and when.

export type ArtworkItem = { id: number; title: string; acceptedBy: string; acceptedOn: string; recordedBy: string };
export type ArtworkList = { artworks: ArtworkItem[]; status: "none" | "waiting" | "accepted"; standardText: string };
export type ArtworkForm = {
  artwork: { id: number; title: string; body: string; imageMime: string; image: number[]; acceptedBy: string; acceptedOn: string };
  business: DocBusiness | null;
  customer: DocParty;
  invoiceNumber: string;
};

function useBytesUrl(bytes: number[] | undefined, mime: string | undefined): string {
  const url = useMemo(() => (bytes && bytes.length && mime ? URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: mime })) : ""), [bytes, mime]);
  useEffect(() => () => (url ? URL.revokeObjectURL(url) : undefined), [url]);
  return url;
}

/** The printable form: letterhead, her text, the artwork, then signature, date and printed name. */
export function ArtworkFormView({ form }: { form: ArtworkForm }) {
  const art = useBytesUrl(form.artwork.image, form.artwork.imageMime);
  const logo = useBytesUrl(form.business?.logo, form.business?.logoMime);
  const contact = [form.business?.address?.replace(/\n/g, ", "), form.business?.phone].filter(Boolean).join("  ");
  return (
    <article className="flex flex-col gap-6 bg-white p-10 text-ink" aria-label="Artwork acceptance form">
      <header className="flex items-center gap-4 border-b border-navy pb-4">
        {logo && <img src={logo} alt="" className="max-h-16 max-w-48" />}
        <div>
          <p className="text-xl font-semibold">{form.business?.name}</p>
          {contact && <p className="text-sm">{contact}</p>}
        </div>
      </header>
      <h1 className="text-center text-lg font-semibold tracking-wide">ARTWORK ACCEPTANCE FORM</h1>
      <p className="text-sm text-slate">
        {form.invoiceNumber}, {form.artwork.title}
      </p>
      <div className="whitespace-pre-line">{form.artwork.body}</div>
      {art && <img src={art} alt={form.artwork.title} className="mx-auto max-h-[28rem] max-w-full border border-slate/30" />}
      <div className="mt-6 grid grid-cols-3 gap-6">
        <div className="col-span-2 border-t border-ink pt-1 text-sm">
          Artwork Accepted By (Signature)
          {form.artwork.acceptedBy && <span className="ml-2 font-semibold">{form.artwork.acceptedBy}</span>}
        </div>
        <div className="border-t border-ink pt-1 text-sm">Date {form.artwork.acceptedOn}</div>
        <div className="col-span-2 mt-6 border-t border-ink pt-1 text-sm">Print Name</div>
      </div>
    </article>
  );
}

/** On a job in Production: the artwork for it, its acceptance, and the owner's standard text. */
export function ArtworkSection({ invoiceId }: { invoiceId: number }) {
  const [list, setList] = useState<ArtworkList | null>(null);
  const [form, setForm] = useState<ArtworkForm | null>(null);
  const [title, setTitle] = useState("");
  const [file, setFile] = useState<File | null>(null);
  const [accept, setAccept] = useState<Record<number, { by: string; on: string }>>({});
  const [text, setText] = useState<string | null>(null);
  const [error, setError] = useState("");
  const fail = (reason: unknown) => setError(String(reason));
  const done = (next: ArtworkList) => {
    setList(next);
    setError("");
  };
  useEffect(() => {
    extCall<ArtworkList>("ext.production.artwork", { id: invoiceId }).then(setList).catch(fail);
  }, [invoiceId]);
  const add = async () => {
    if (!file) return fail("Pick the artwork picture first.");
    const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
    extCall<ArtworkList>("ext.production.artwork_add", { id: invoiceId, title, mime: file.type, bytes })
      .then((next) => {
        done(next);
        setTitle("");
        setFile(null);
      })
      .catch(fail);
  };
  return (
    <section className="flex flex-col gap-3" aria-label="Artwork">
      <h2 className="text-lg font-semibold text-navy">Artwork acceptance</h2>
      {error && <p className="text-coral">{error}</p>}
      {list?.artworks.map((art) => {
        const entry = accept[art.id] ?? { by: "", on: localDay() };
        return (
          <div key={art.id} className="flex flex-wrap items-end gap-2 rounded border border-slate/30 bg-white p-2">
            <p className="min-w-40 font-semibold">{art.title}</p>
            {art.acceptedBy ? (
              <p className="text-sm">
                Accepted by {art.acceptedBy} on {art.acceptedOn}
              </p>
            ) : (
              <>
                <TextInput label="Accepted by" value={entry.by} onChange={(event) => setAccept({ ...accept, [art.id]: { ...entry, by: event.target.value } })} />
                <TextInput label="Date accepted" value={entry.on} onChange={(event) => setAccept({ ...accept, [art.id]: { ...entry, on: event.target.value } })} />
                <Button variant="secondary" onClick={() => extCall<ArtworkList>("ext.production.artwork_accept", { artwork: art.id, acceptedBy: entry.by, acceptedOn: entry.on }).then(done).catch(fail)}>
                  Record acceptance
                </Button>
              </>
            )}
            <Button variant="secondary" onClick={() => extCall<ArtworkForm>("ext.production.artwork_form", { artwork: art.id }).then(setForm).catch(fail)}>
              Open the form
            </Button>
          </div>
        );
      })}
      <div className="flex flex-wrap items-end gap-2">
        <TextInput label="Artwork name, such as Front logo" value={title} onChange={(event) => setTitle(event.target.value)} />
        <label className="flex flex-col gap-1">
          Artwork picture (PNG or JPG)
          <input type="file" accept="image/png,image/jpeg" onChange={(event) => setFile(event.target.files?.[0] ?? null)} />
        </label>
        <Button onClick={add}>Add artwork</Button>
        <Button variant="secondary" onClick={() => setText(text === null ? (list?.standardText ?? "") : null)}>
          {text === null ? "Edit my standard text" : "Cancel"}
        </Button>
      </div>
      {text !== null && (
        <div className="flex flex-col gap-2">
          <TextArea label="Standard text above the artwork. {business} and {customer} are filled in." rows={6} value={text} onChange={(event) => setText(event.target.value)} />
          <Button onClick={() => extCall<ArtworkList>("ext.production.artwork_text_save", { id: invoiceId, text }).then((next) => { done(next); setText(null); }).catch(fail)}>
            Save my standard text
          </Button>
        </div>
      )}
      {form && (
        <CopyOverlay onClose={() => setForm(null)}>
          <ArtworkFormView form={form} />
        </CopyOverlay>
      )}
    </section>
  );
}
