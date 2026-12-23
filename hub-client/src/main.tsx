// FAB Intel's screens: the Hub's, plus the client's own pages by the ids in pack/extensions.toml,
// and the panels it adds to the Hub's quote editor (contract 5f).
import { mountHub } from "../.hub/crates/hub-app/src/hub";
import QuoteCheck from "./QuoteCheck";
import { AddFromProducts, Products } from "./Products";
import { AddDecoration, DecorationPage } from "./Decoration";
import { Presentations } from "./Presentations";
import PurchaseOrders from "./PurchaseOrders";
import { Production } from "./Production";
import { Brief } from "./Brief";
import { Tracker } from "./Tracker";
import { Import } from "./Import";
import { Vendors } from "./Vendors";
import { Spend } from "./Spend";
import { Shipping } from "./Shipping";
import { Rules } from "./Rules";
import { Connections } from "./Connections";
import { MailPage } from "./Mail";
import { CardPayments } from "./CardPayments";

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
  },
  quoteLineSources: [
    { page: "ext.products.board", label: "Add from products", component: AddFromProducts },
    { page: "ext.decoration.board", label: "Add decoration", component: AddDecoration },
  ],
  // The layout of the FAB Intel demo the owner saw: Run the business, then her price lists, then
  // what every Hub build has. Codes are the module numbers in the agreement's Schedule A.
  // The Hub still hides any page whose part is off or that the role may not open.
  menu: [
    {
      label: "Run the business",
      items: [
        { id: "ext.brief.board", code: "1.6" },
        { id: "customers", label: "Contacts and Clients", code: "1.2" },
        { id: "ext.connect.mail", label: "Mail", code: "1.11" },
        { id: "ext.presentations.board", code: "1.10" },
        { id: "quotes", code: "1.3" },
        { id: "ext.orders.board", label: "Purchase Orders", code: "1.8" },
        { id: "invoices", label: "Invoices and Payments", code: "1.4" },
        { id: "ext.connect.payments", label: "Card Payments", code: "1.12" },
        { id: "ext.spend.board", label: "Expenses and Payments Owed", code: "1.12" },
        { id: "ext.spend.rules", label: "Terms and Service Contracts", code: "1.12" },
        { id: "ext.production.board", code: "1.13" },
        { id: "ext.production.tracker", label: "Job Cost Tracker", code: "1.13" },
        { id: "ext.production.shipping", label: "UPS Shipping", code: "1.13" },
      ],
    },
    {
      label: "Price lists",
      items: [
        { id: "ext.products.board" },
        { id: "ext.decoration.board", code: "1.9" },
        { id: "ext.orders.vendors", label: "Vendors", code: "1.8" },
        { id: "ext.pricing.quote_check" },
      ],
    },
    {
      label: "Every Hub build",
      items: [
        { id: "roi", label: "ROI", code: "1.7" },
        { id: "dashboard" },
        { id: "desk", label: "Private Assistant" },
        { id: "wiki", label: "Knowledge Wiki" },
        { id: "review", label: "Review queue" },
      ],
    },
    {
      label: "Set up",
      items: [
        { id: "answers", label: "My FAB Intel" },
        { id: "users", label: "People" },
        { id: "ext.import.board", label: "Import and OpenAI", code: "1.5" },
        { id: "ext.connect.board", label: "Connections", code: "1.11" },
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
    start: "ext.brief.board",
    policySignedAtInstall: true,
    support: "Dr. Data",
  },
});
