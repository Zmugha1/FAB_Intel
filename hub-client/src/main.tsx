// FAB Intel's screens: the Hub's, plus the client's own pages by the ids in pack/extensions.toml,
// and the panels it adds to the Hub's quote editor (contract 5f).
import { mountHub } from "../.hub/crates/hub-app/src/hub";
import QuoteCheck from "./QuoteCheck";
import { AddFromProducts, Products } from "./Products";
import { AddDecoration, DecorationPage } from "./Decoration";
import { Presentations } from "./Presentations";
import PurchaseOrders from "./PurchaseOrders";
import { Production } from "./Production";

mountHub({
  pages: {
    "ext.pricing.quote_check": QuoteCheck,
    "ext.products.board": Products,
    "ext.decoration.board": DecorationPage,
    "ext.presentations.board": Presentations,
    "ext.orders.board": PurchaseOrders,
    "ext.production.board": Production,
  },
  quoteLineSources: [
    { page: "ext.products.board", label: "Add from products", component: AddFromProducts },
    { page: "ext.decoration.board", label: "Add decoration", component: AddDecoration },
  ],
  // The menu in the order of the agreement's Schedule A and the owner's own order of work
  // (STZ 7.1): customer, presentation, quote, invoice, purchase orders, production.
  // The Hub still hides any page whose part is off or that the role may not open.
  menu: [
    { label: "", items: ["home"] },
    {
      label: "Orders",
      items: ["customers", "ext.presentations.board", "quotes", "invoices", "ext.orders.board", "ext.production.board"],
    },
    { label: "Price lists", items: ["ext.products.board", "ext.decoration.board", "ext.pricing.quote_check"] },
    { label: "Results", items: ["dashboard", "roi"] },
    { label: "Ask and approve", items: ["review", "agents", "desk", "search", "wiki"] },
    { label: "Set up", items: ["answers", "documents"] },
  ],
});
