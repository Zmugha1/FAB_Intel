// FAB Intel's screens: the Hub's, plus the client's own pages by the ids in pack/extensions.toml,
// and the panels it adds to the Hub's quote editor (contract 5f).
import { mountHub } from "../.hub/crates/hub-app/src/hub";
import QuoteCheck from "./QuoteCheck";
import { AddFromProducts, Products } from "./Products";
import { AddDecoration, DecorationPage } from "./Decoration";
import { Presentations } from "./Presentations";
import PurchaseOrders from "./PurchaseOrders";
import { Production } from "./Production";
import { Brief, startBackgroundSync } from "./Brief";
import { Tracker } from "./Tracker";
import { Import } from "./Import";
import { Vendors } from "./Vendors";
import { Spend } from "./Spend";
import { Shipping } from "./Shipping";
import { Rules } from "./Rules";
import { Connections } from "./Connections";
import { MailPage } from "./Mail";
import { CardPayments } from "./CardPayments";
import { Backups } from "./Backups";
import { Guide } from "./Guide";
import { HELP } from "./help";
import pkg from "../package.json";

mountHub({
  pages: {
    "ext.pricing.quote_check": QuoteCheck,
    "ext.products.board": Products,
    "ext.decoration.board": DecorationPage,
    "ext.presentations.board": Presentations,
    "ext.orders.board": PurchaseOrders,
    "ext.production.board": Production,
    "ext.brief.board": Brief,
    "ext.production.tracker": Tracker,
    "ext.import.board": Import,
    "ext.orders.vendors": Vendors,
    "ext.spend.board": Spend,
    "ext.production.shipping": Shipping,
    "ext.spend.rules": Rules,
    "ext.connect.board": Connections,
    "ext.connect.mail": MailPage,
    "ext.connect.payments": CardPayments,
    "ext.connect.backups": Backups,
    "ext.brief.guide": Guide,
  },
  quoteLineSources: [
    { page: "ext.products.board", label: "Add from products", component: AddFromProducts },
    { page: "ext.decoration.board", label: "Add decoration", component: AddDecoration },
  ],
  // The layout of the FAB Intel demo the owner saw: Run the business, then her price lists, then
  // her tools. No module numbers on screen.
  // The Hub still hides any page whose part is off or that the role may not open.
  menu: [
    {
      label: "Run the business",
      items: [
        { id: "morning", label: "Morning Brief" },
        { id: "customers", label: "Contacts and Clients" },
        { id: "ext.connect.mail", label: "Mail" },
        { id: "ext.presentations.board" },
        { id: "quotes" },
        { id: "ext.orders.board", label: "Purchase Orders" },
        { id: "invoices", label: "Invoices and Payments" },
        { id: "ext.connect.payments", label: "Card Payments" },
        { id: "ext.spend.board", label: "Expenses and Payments Owed" },
        { id: "ext.spend.rules", label: "Terms and Service Contracts" },
        { id: "ext.production.board" },
        { id: "ext.production.tracker", label: "Job Cost Tracker" },
        { id: "ext.production.shipping", label: "UPS Shipping" },
      ],
    },
    {
      label: "Price lists",
      items: [
        { id: "ext.products.board" },
        { id: "ext.decoration.board" },
        { id: "ext.orders.vendors", label: "Vendors" },
        { id: "ext.pricing.quote_check" },
      ],
    },
    {
      label: "Tools",
      items: [
        { id: "roi", label: "ROI" },
        { id: "dashboard" },
        { id: "desk", label: "Private Assistant" },
        { id: "wiki", label: "Knowledge Wiki" },
        { id: "review", label: "Review queue" },
      ],
    },
    {
      label: "Set up",
      items: [
        { id: "ext.brief.guide", label: "How to use FAB Intel" },
        { id: "answers", label: "My FAB Intel" },
        { id: "users", label: "People" },
        { id: "ext.import.board", label: "Import and OpenAI" },
        { id: "ext.connect.board", label: "Connections" },
        { id: "ext.connect.backups", label: "Backups" },
        { id: "telemetry" },
        { id: "documents" },
      ],
    },
  ],
  look: {
    // The palette from the demo: navy, red, orange and cream.
    colors: {
      navy: "#1E2A4A",
      cream: "#FBF4E6",
      ink: "#1A1A1A",
      slate: "#5F6472",
      teal: "#2A7F5F",
      coral: "#A3201F",
      accent: "#C1272D",
      accent2: "#E8772E",
      eyebrow: "#B8561A",
    },
    menuOnly: true,
    start: "morning",
    policySignedAtInstall: true,
    support: "Dr. Data",
    product: { name: "FAB Intel", version: pkg.version },
    help: HELP,
  },
});

// Her connected apps sync while the app is open, so the Morning Brief reads fresh records.
startBackgroundSync();
