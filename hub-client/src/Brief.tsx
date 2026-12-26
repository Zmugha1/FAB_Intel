// The first FAB brief board (agreement module 1.6), kept for its page id. The menu now opens the Hub's
// Dynamic Morning Brief, whose FAB sections come from ext.brief.sec_*. Also runs the background sync.
import { useEffect, useState } from "react";
import { PageSummary, extCall, openPage } from "../.hub/crates/hub-app/src/kit";
import { localDay } from "./Production";

const SYNC_KEY = "fab.connect.lastSync";

/** True when the last good sync was over 15 minutes ago. */
export function syncDue(now = Date.now()): boolean {
  try {
    return now - Number(window.localStorage.getItem(SYNC_KEY) ?? 0) >= 15 * 60 * 1000;
  } catch {
    return true;
  }
}

function markSynced(now = Date.now()): void {
  try {
    window.localStorage.setItem(SYNC_KEY, String(now));
  } catch {
    // No storage: the next check syncs again.
  }
}

/**
 * Her connected apps (mail, card payments, UPS, folders) sync while FAB Intel is open, at most every
 * 15 minutes, so the Morning Brief reads fresh records. Staff cannot sync: their call is refused
 * quietly and nothing is marked.
 */
export function startBackgroundSync(call: (name: string) => Promise<unknown> = (name) => extCall(name), every = 5 * 60 * 1000): () => void {
  let running = false;
  const tick = () => {
    if (running || !syncDue()) return;
    running = true;
    call("ext.connect.sync")
      .then(() => markSynced())
      .catch(() => undefined)
      .finally(() => {
        running = false;
      });
  };
  tick();
  const timer = window.setInterval(tick, every);
  return () => window.clearInterval(timer);
}

export type BriefItem = { tone: "warn" | "hold" | "ok"; title: string; detail: string; go: string };
export type BriefView = { date: string; openQuotes: number; posInMotion: number; receivables: number; lateJobs: number; items: BriefItem[] };

const STRIPE: Record<BriefItem["tone"], string> = { warn: "bg-coral", hold: "bg-accent2", ok: "bg-teal" };

const dollars = (value: number) => value.toLocaleString("en-US", { style: "currency", currency: "USD" });

function weekday(date: string): string {
  const parsed = new Date(`${date}T12:00:00`);
  return Number.isNaN(parsed.getTime()) ? date : parsed.toLocaleDateString("en-US", { weekday: "long", month: "long", day: "numeric" });
}

export function BriefList({ brief, onOpen }: { brief: BriefView; onOpen: (page: string) => void }) {
  const count = brief.items.length;
  return (
    <div className="flex flex-col gap-5">
      <p className="text-xl font-semibold text-navy">
        Good morning. {count === 0 ? "Nothing is waiting on you" : count === 1 ? "1 thing today" : `${count} things today`}, {weekday(brief.date)}.
      </p>
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        {[
          [dollars(brief.openQuotes), "Open quotes"],
          [String(brief.posInMotion), "Purchase orders in motion"],
          [dollars(brief.receivables), "Receivables due"],
          [String(brief.lateJobs), "Late jobs"],
        ].map(([value, label]) => (
          <div key={label} className="rounded-lg border border-slate/30 bg-white p-4">
            <p className="text-2xl font-bold tabular-nums text-navy">{value}</p>
            <p className="text-sm text-slate">{label}</p>
          </div>
        ))}
      </div>
      <ul className="flex flex-col gap-2">
        {brief.items.map((item) => (
          <li key={`${item.title}-${item.detail}`}>
            <button
              type="button"
              onClick={() => onOpen(item.go)}
              className="flex w-full items-stretch gap-3 rounded-lg border border-slate/30 bg-white px-3 py-3 text-left hover:border-navy"
            >
              <span className={`w-1 shrink-0 rounded ${STRIPE[item.tone]}`} />
              <span className="flex flex-col">
                <span className="font-semibold text-ink">{item.title}</span>
                <span className="text-sm text-slate">{item.detail}</span>
              </span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}

export function Brief() {
  const [brief, setBrief] = useState<BriefView | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    const load = () =>
      extCall<BriefView>("ext.brief.today", { today: localDay() })
        .then(setBrief)
        .catch((reason) => setError(String(reason)));
    void load();
  }, []);
  if (error) return <PageSummary tone="warn" status="The brief could not be built." todo={error} />;
  if (!brief) return <p className="text-slate">Building today's brief.</p>;
  return <BriefList brief={brief} onOpen={openPage} />;
}
