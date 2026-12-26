// "How this page works" under every page title (Hub look.help, R35q). Plain steps for Mary Jane and
// Lauren. Owner lines show only to the owner.
import type { PageHelp } from "../.hub/crates/hub-app/src/extensions";

export const HELP: Record<string, PageHelp> = {
  morning: {
    what: "Your day in sections: approvals, follow-ups, production and shipping, then news for promotional products, Milwaukee and Waukesha business, and food and beverage.",
    first: "Start at the top. Lines marked Needs you come first in each section. Open goes to the record.",
    steps: [
      "Act on Waiting on you, then Follow up today.",
      "Check Production and shipping for anything due in hands soon.",
      "Read the news desks. Each headline has a short note on what it may mean and one move to try. A local model writes it.",
    ],
    buttons: [
      ["Open", "Goes to the quote, order, job or mail the line came from."],
      ["Read now", "Builds the brief again from the records and the news feeds."],
    ],
    owner: [
      "Money, Mail, and Backups and connections show only to you.",
      "Mail lists sender and subject from the last day. Mail on a job is marked Needs action.",
      "The brief builds itself at 8:00, then checks in at 12:00 and 16:00. Your apps sync while FAB Intel is open, at most every 15 minutes.",
    ],
  },
  "ext.brief.board": {
    what: "Today's work in one list: what waits on you, what is late, and what is due.",
    first: "Read the top line. Open any line to go straight to it.",
    buttons: [["A line", "Opens the page where you act on it."]],
    owner: ["Your email, card payments, UPS and folders sync when you open this page, at most every 15 minutes.", "A red line means a connection or a backup failed. It says why."],
  },
  "ext.brief.guide": {
    what: "How FAB Intel runs the business, from first contact to closed job.",
    first: "Read section 2, A job from start to finish.",
  },
  customers: {
    what: "Every client and prospect, with NAP2E: name, address, 2 phones and 2 emails, and a customer number.",
    first: "Add the client before you research products for them.",
    steps: ["Add a contact.", "Fill the checklist: address, main phone, email, vector logo.", "Pick which business the client belongs to."],
    owner: ["Upload each business's letterhead here. Every document prints on it."],
  },
  "ext.connect.mail": {
    what: "Your inbox mail filed on the job it names, and mail sent from a job. Kept on this computer only.",
    first: "Press Check for new mail. Then pick the job for any message not filed.",
    buttons: [
      ["Check for new mail", "Reads new mail from your connected inboxes."],
      ["Show only mail not on a job", "The messages that need you to pick a job."],
      ["Write an email", "Sends from one of your addresses, with files attached."],
    ],
  },
  "ext.presentations.board": {
    what: "Products you picked for one client, at the price you chose. Not a quote.",
    first: "Pick 3 to 5 products that fit what the client asked for.",
    steps: ["Pick the client.", "Add products from your Products list.", "Set the price for this client.", "Print or send the copy. Supplier, item number and cost never show."],
  },
  quotes: {
    what: "Quotes with your rules: gross profit margin, holds and sales tax by where it ships.",
    first: "Pick the client and where the order ships.",
    steps: ["Add lines from Products and Decoration.", "Add shipping, setup and less-than-minimum fees.", "Send it for approval.", "Under 25% margin or no inventory, it holds and says why."],
    owner: ["Approve or return quotes waiting on you. A held quote needs your reason to go ahead."],
  },
  "ext.orders.board": {
    what: "One purchase order per vendor from an invoice, numbered after it, at cost.",
    first: "Pick an invoice, then Assign vendors.",
    steps: ["Name the vendor for each line.", "Make the purchase orders.", "Mary Jane approves each one.", "Mark it sent, then confirmed. Receive it on Production."],
    buttons: [["Import your PO sheet", "Brings your past purchase orders in from the Google Sheet saved as Excel."]],
  },
  invoices: {
    what: "Invoices made from won quotes, what is paid and what is owed.",
    first: "Open an invoice to see its balance.",
    steps: ["A won quote becomes an invoice.", "Shipping to follow makes a follow-up invoice.", "Record a payment, or let Card Payments record it."],
  },
  "ext.connect.payments": {
    what: "Payments from Stripe and Square. One that names an invoice is already recorded.",
    first: "Look at Waiting. Pick the invoice and press Record.",
    buttons: [
      ["Record", "Puts the payment on the invoice you picked."],
      ["Not an invoice", "Sets aside a payment that is not for an invoice."],
      ["Check Stripe and Square now", "Reads new payments."],
    ],
    owner: ["Tip: put the invoice number in the Stripe or Square description and it records itself."],
  },
  "ext.spend.board": {
    what: "Business receipts, money you paid personally, and payments the business owes.",
    first: "Add a receipt photo. It is read on this computer.",
  },
  "ext.spend.rules": {
    what: "Your terms with your own values, printed on every sales order, and your monthly service contracts.",
    first: "Fill in your restocking fee and notice days.",
  },
  "ext.production.board": {
    what: "Every invoiced job on a board in your steps.",
    first: "Open a job to move it, receive what came in, deliver it and close it.",
    steps: ["Receive and inspect: good, short and damaged.", "Deliver: an unpaid job holds unless the owner releases it.", "Close with its real cost."],
    buttons: [
      ["Edit steps", "The owner sets the steps, in order."],
      ["Add to Google Calendar", "Puts the in-hands date on your calendar."],
      ["Email the customer", "Writes from the job. The mail stays on the job."],
    ],
  },
  "ext.production.tracker": {
    what: "Every job's cost, profit and margin, in your own workbook's columns.",
    first: "Import FAB-Job_Costs.xlsx once. New jobs add themselves.",
    owner: ["Download is yours only. Commission shows only to you."],
  },
  "ext.production.shipping": {
    what: "UPS charges per tracking number, put on their jobs, and live UPS status.",
    first: "Export the UPS invoice from the UPS Billing Center and import it.",
  },
  "ext.products.board": {
    what: "Products with price breaks, minimums, sizes, colors and collections.",
    first: "Add the products you quote most.",
  },
  "ext.decoration.board": {
    what: "Decorators and their price lists: run charges and every fee on its own line.",
    first: "Add each decorator's price list.",
  },
  "ext.orders.vendors": {
    what: "Your vendor directory in your own columns.",
    first: "Import your Preferred Vendors sheet.",
  },
  "ext.pricing.quote_check": {
    what: "A quick check of one quote: margin, holds, alerts and tax.",
    first: "Enter the lines and where it ships, then Check quote.",
  },
  roi: { what: "What FAB Intel saves you, against your own starting numbers.", first: "Confirm your starting numbers." },
  dashboard: { what: "Quotes sent, won and lost, margins and turnaround at a glance." },
  desk: {
    what: "Ask about your business. It answers only from your Documents and says which file it used.",
    first: "Add documents first: your policy, price sheets, how-tos.",
  },
  wiki: { what: "Short pages on how your business works that are not in any document.", first: "Write one page, such as how you handle a rush order." },
  review: { what: "Drafts waiting for a person to check them." },
  answers: { what: "Your interview answers in your own words. Every draft starts from them.", first: "Correct anything that is not how you work." },
  users: { what: "Who signs in and their role.", first: "Add Lauren as staff." },
  "ext.import.board": {
    what: "Your OpenAI key and where each kind of work runs: on this computer, or your OpenAI account with names hidden.",
    first: "Paste your OpenAI key.",
  },
  "ext.connect.board": {
    what: "Your email, Stripe, Square, UPS and Drive folders, connected once.",
    first: "Add your Titan email, then press Test.",
    buttons: [
      ["Add a connection", "Pick the kind; the steps for that app show under the form."],
      ["Test", "Signs in and reads nothing."],
      ["Sync now", "Reads what is new."],
    ],
  },
  "ext.connect.backups": {
    what: "Every backup, sealed with your backup password and kept in your own Drive folder.",
    first: "Check the last good backup is from today.",
    steps: ["Backups run at 12:30 and 18:30 while you are signed in on the office computer.", "If you lose the backup password, set a new one here. A fresh backup is made with it."],
    buttons: [
      ["Back up now", "Makes one backup straight away."],
      ["Lost the backup password?", "Sets a new one. Older backups keep the old password."],
    ],
  },
  telemetry: {
    what: "How your system is doing: each number is green, yellow or red against the lines Dr. Data set for you.",
    first: "Look at Needs attention. If it is empty, everything is green.",
    owner: ["Dr. Data reviews this page with you each month. It holds counts only, never your records."],
  },
  documents: { what: "Your documents. The Private Assistant answers from these.", first: "Add your business policy and price sheets." },
};
