import { useEffect, useState, type ReactNode } from "react";
import { extCall, openPage } from "../.hub/crates/hub-app/src/kit";

// How to use FAB Intel: the page Mary Jane and Lauren read first. The owner sees every part; staff
// see their own. Approved by Zubia on 2026-12-22.

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex max-w-4xl flex-col gap-2">
      <h2 className="text-lg font-semibold text-navy">{title}</h2>
      {children}
    </section>
  );
}

function Go({ id, children }: { id: string; children: ReactNode }) {
  return (
    <button type="button" className="font-medium text-navy underline" onClick={() => openPage(id)}>
      {children}
    </button>
  );
}

function Table({ head, rows }: { head: string[]; rows: (string | ReactNode)[][] }) {
  return (
    <div className="overflow-x-auto">
      <table className="min-w-full text-sm">
        <thead>
          <tr className="text-left text-slate">
            {head.map((h) => (
              <th key={h} className="px-2 py-1 font-medium">
                {h}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, n) => (
            <tr key={n} className="border-t border-slate/20 align-top">
              {row.map((cell, m) => (
                <td key={m} className="px-2 py-1">
                  {cell}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export const JOB_STEPS: [string, string, string][] = [
  ["customers", "Contacts and Clients", "Add the client: name, address, 2 phones, 2 emails. Each gets a customer number."],
  ["ext.presentations.board", "Presentations", "Pick products for the client. Your cost, supplier and item numbers never show."],
  ["quotes", "Quotes", "Build the quote and pick where it ships. Under 25% margin or no inventory, it holds and alerts you."],
  ["invoices", "Invoices and Payments", "A won quote becomes an invoice. A payment that names the invoice number records itself."],
  ["ext.orders.board", "Purchase Orders", "One PO per vendor, numbered from the invoice. You approve each one before it goes out."],
  ["ext.production.board", "Production", "Receive and inspect, then deliver. An unpaid job holds delivery unless you release it."],
  ["ext.production.tracker", "Job Cost Tracker", "Every job's real cost, profit and margin, in your own columns."],
];

export const COMMONSKU: [string, string][] = [
  ["Clients and contacts (CRM)", "Contacts and Clients"],
  ["Presentations", "Presentations"],
  ["Estimates and quotes", "Quotes, and Quote check for a quick calculation"],
  ["Sales orders", "Production, Sales Order button on each job"],
  ["Purchase orders from the order", "Purchase Orders, one per vendor, approved by you"],
  ["Decorator pricing", "Decoration"],
  ["Product catalog", "Products"],
  ["Artwork and proofs", "Production, artwork section on each job"],
  ["Invoicing", "Invoices and Payments"],
  ["Payments", "Card Payments (Stripe and Square)"],
  ["Production board", "Production"],
  ["Job costing, margins and commissions", "Job Cost Tracker"],
  ["Shipping and tracking", "UPS Shipping"],
  ["Vendor directory", "Vendors"],
  ["Email in the workflow", "Mail, and Email the customer on each job"],
  ["Dashboards", "Morning Brief, Dashboard, ROI"],
];

export const NOT_YET: [string, string][] = [
  ["ESP product search inside quoting", "Parked until you decide on ASI's API fee. Search ESP as today and save the product page to the Import page."],
  ["Live supplier inventory and order status (PromoStandards)", "Not built yet. Each supplier issues its own login."],
  ["Client approves a quote or proof online, and you see when they opened it", "Not built yet. It needs a small web page for one quote at a time."],
  ["Web shops and company stores", "Phase 2, with your websites."],
  ["QuickBooks or Xero", "Not asked for."],
];

export function GuideView({ owner }: { owner: boolean }) {
  return (
    <div className="flex flex-col gap-6">
      <Section title="1. What FAB Intel is">
        <p>
          FAB Intel runs Food and Beverage Merch, WurkHub and WiscoMary from one place. It runs on the office computer. Your data stays there. You and Lauren sign in from your own computers in a browser.
        </p>
      </Section>

      <Section title="2. A job from start to finish">
        <ol className="list-decimal pl-5">
          {JOB_STEPS.map(([id, name, what]) => (
            <li key={id}>
              <Go id={id}>{name}</Go>. {what}
            </li>
          ))}
        </ol>
      </Section>

      <Section title="3. Every day">
        <ul className="list-disc pl-5">
          <li>
            Open the <Go id="morning">Morning Brief</Go> first. It lists what waits on you, what is due in hands, and news from your industry with a short note on what it may mean{owner ? ". Your email, payments and UPS sync while FAB Intel is open" : ""}.
          </li>
          {owner && (
            <>
              <li>
                <Go id="ext.connect.mail">Mail</Go> files your email on its job.
              </li>
              <li>
                <Go id="ext.connect.payments">Card Payments</Go> holds a payment that did not name an invoice. Pick the invoice and click Record.
              </li>
            </>
          )}
          <li>Every page has How this page works under its title. Open it when you are not sure.</li>
        </ul>
      </Section>

      {!owner && (
        <Section title="Your first day, Lauren">
          <ol className="list-decimal pl-5">
            <li>Read section 2 above, then open each page in that order and read How this page works.</li>
            <li>
              Qualify the client before you research. Then pick 3 to 5 products, not 20 to 30, on <Go id="ext.presentations.board">Presentations</Go>.
            </li>
            <li>
              Build the quote on <Go id="quotes">Quotes</Go>. Use <Go id="ext.pricing.quote_check">Quote check</Go> for shipping, less-than-minimum, color changes and setup fees before you send it for approval.
            </li>
            <li>Mary Jane approves every quote, discount and purchase order for now.</li>
            <li>Press Feedback on any page when something is unclear.</li>
          </ol>
        </Section>
      )}

      <Section title="4. Who sees what">
        <Table
          head={["", "Mary Jane", "Lauren"]}
          rows={[
            ["Quotes, invoices, purchase orders, production", "Yes", "Yes"],
            ["Approve quotes, purchase orders and discounts", "Yes", "No, asks Mary Jane"],
            ["Costs and margins", "Yes", "Yes, never shown to customers"],
            ["Download client or vendor lists", "Yes", "No"],
            ["Mail, Card Payments, Connections, Expenses", "Yes", "No"],
            ["Commission", "Yes", "No"],
          ]}
        />
      </Section>

      <Section title="5. Where AI is used">
        <ul className="list-disc pl-5">
          <li>On this computer only: the Private Assistant, receipt photos, photos of handwritten notes. Nothing leaves.</li>
          <li>Your OpenAI account: old quotes and vendor POs, with names, emails, phones and addresses hidden first. Art ideas from a text prompt only.</li>
          <li>Never sent to AI: your email, card payments, passwords.</li>
        </ul>
      </Section>

      <Section title="6. Your three databases">
        <p>Everything you do lands in one of three places. Each grows with your business.</p>
        <Table
          head={["Database", "What it holds", "How it grows"]}
          rows={[
            [
              "Business records",
              "Clients, quotes, invoices, payments, purchase orders, production, job costs, vendors, expenses, terms, your answers, mail, connections. Passwords and keys stay locked inside.",
              "Every job adds to it. Over time it is your price history, your win rate and your margins by client, product and vendor.",
            ],
            ["Knowledge", "Your wiki, documents, price sheets, letterheads and how-tos.", "Every document you add makes the Private Assistant answer more like you."],
            [
              "Audit log",
              "Who did what and when: every approval, every AI request and exactly what was sent, every sync. Nothing in it can be changed or deleted.",
              "One line per action. It is how you check work, prove what went to a client, and see what the system learned.",
            ],
          ]}
        />
        <p>All three are backed up to your Google Drive folder on a schedule, sealed with your backup password. The backup includes the key that unlocks your saved passwords.</p>
      </Section>

      <Section title="7. Your backups">
        {owner ? (
          <ul className="list-disc pl-5">
            <li>Backups run at 12:30 and 18:30 while you are signed in on the office computer. Lock the screen when you leave; do not sign out.</li>
            <li>Each backup is one sealed file in your own Drive folder. The newest 14 are kept, about a week.</li>
            <li>Your backup password opens them. Write it down and keep it away from this computer. Dr. Data cannot open a backup without it, and cannot recover it.</li>
            <li>
              Lost it? Open <Go id="ext.connect.backups">Backups</Go> and set a new one. A fresh backup is made with it straight away. Backups made before keep the old password.
            </li>
            <li>If the office computer fails, Dr. Data restores everything onto a new one from your Drive folder, with you typing the backup password.</li>
            <li>A red line on the Morning Brief says when a backup failed.</li>
          </ul>
        ) : (
          <p>Mary Jane&apos;s computer backs up everything twice a day, sealed with her backup password. You do not need to do anything.</p>
        )}
      </Section>

      <Section title="8. Your AI and data policy">
        <ul className="list-disc pl-5">
          <li>The policy says what FAB Intel does with your data, who may do what, and what leaves this computer. Open it any time from AI and data policy at the bottom of the menu, and print it or save it as a PDF.</li>
          <li>{owner ? "You sign it. Everyone else accepts it the first time they sign in." : "You accept it the first time you sign in. Mary Jane signs it."}</li>
          <li>When the setup changes, the policy changes and is signed and accepted again.</li>
        </ul>
      </Section>

      {owner && (
        <Section title="9. Managed intelligence telemetry">
          <p>
            <Go id="telemetry">Managed intelligence telemetry</Go> shows how your system is doing: each number green, yellow or red. Dr. Data reviews it with you each month and keeps every number green. It holds counts only, never your records.
          </p>
        </Section>
      )}

      <Section title={owner ? "10. How FAB Intel covers what commonsku does" : "9. How FAB Intel covers what commonsku does"}>
        <Table head={["commonsku", "In FAB Intel"]} rows={COMMONSKU.map(([a, b]) => [a, b])} />
        <p className="font-medium">Not built yet</p>
        <Table head={["What", "Why"]} rows={NOT_YET.map(([a, b]) => [a, b])} />
      </Section>

      <Section title={owner ? "11. When something goes wrong" : "10. When something goes wrong"}>
        <ul className="list-disc pl-5">
          {owner && <li>A red line on the Morning Brief says which connection or backup failed and why.</li>}
          <li>Press Feedback on any page and say what happened. It reaches Dr. Data with the page you were on.</li>
        </ul>
      </Section>
    </div>
  );
}

export function Guide() {
  const [owner, setOwner] = useState<boolean | null>(null);
  useEffect(() => {
    extCall<{ owner: boolean }>("ext.brief.guide")
      .then((r) => setOwner(r.owner))
      .catch(() => setOwner(false));
  }, []);
  if (owner === null) return <p className="text-slate">Opening the guide.</p>;
  return <GuideView owner={owner} />;
}
