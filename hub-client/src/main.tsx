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
});
