// FAB Intel on the Dr. Data Hub (Build Rules 2.1). The Hub is the app. This crate adds the
// client's own name, screens and quote check through the extension contract.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod artwork;
mod brief;
mod cmd;
mod decoration;
mod hub;
mod importer;
mod presentations;
mod money;
mod orders;
mod pricing;
mod production;
mod products;
mod tracker;

use hub_app_lib::extension::{ExtCommand, ExtMigration, ExtPricing, Extension};

/// Every FAB table change, in order. Never edit one that has shipped; add a new one.
pub fn migrations() -> Vec<ExtMigration> {
    vec![
        ExtMigration { name: "001_quote_check", sql: pricing::MIGRATION },
        ExtMigration { name: "002_products", sql: products::MIGRATION },
        ExtMigration { name: "003_decoration", sql: decoration::MIGRATION },
        ExtMigration { name: "004_presentations", sql: presentations::MIGRATION },
        ExtMigration { name: "005_purchase_orders", sql: orders::MIGRATION },
        ExtMigration { name: "006_production", sql: production::MIGRATION },
        ExtMigration { name: "007_po_detail", sql: orders::DETAIL_MIGRATION },
        ExtMigration { name: "008_job_tracker", sql: tracker::MIGRATION },
        ExtMigration { name: "009_artwork", sql: artwork::MIGRATION },
    ]
}

macro_rules! cmd {
    ($name:expr, $module:ident, $run:ident) => {
        ExtCommand { name: $name, part: $module::PART, pages: &[$module::PAGE], run: $module::$run }
    };
    ($name:expr, $module:ident, $run:ident, $($page:expr),+) => {
        ExtCommand { name: $name, part: $module::PART, pages: &[$module::PAGE, $($page),+], run: $module::$run }
    };
}

fn extension() -> Extension {
    Extension {
        provider: "fab_intel",
        parts: &[pricing::PART, products::PART, decoration::PART, presentations::PART, orders::PART, production::PART, brief::PART, importer::PART],
        commands: vec![
            ExtCommand { name: "ext.pricing.check", part: pricing::PART, pages: &[pricing::PAGE], run: pricing::run_check },
            ExtCommand { name: "ext.pricing.recent", part: pricing::PART, pages: &[pricing::PAGE], run: pricing::run_recent },
            ExtCommand { name: "ext.pricing.destinations", part: pricing::PART, pages: &[pricing::PAGE], run: pricing::run_destinations },
            cmd!("ext.products.board", products, run_board),
            cmd!("ext.products.get", products, run_get),
            cmd!("ext.products.save", products, run_save),
            cmd!("ext.products.lines", products, run_lines),
            cmd!("ext.products.collection_save", products, run_collection_save),
            cmd!("ext.products.collection_lines", products, run_collection_lines),
            cmd!("ext.decoration.board", decoration, run_board, products::PAGE),
            cmd!("ext.decoration.save", decoration, run_save, products::PAGE),
            cmd!("ext.decoration.lines", decoration, run_lines, products::PAGE),
            cmd!("ext.presentations.board", presentations, run_board),
            cmd!("ext.presentations.get", presentations, run_get),
            cmd!("ext.presentations.save", presentations, run_save),
            cmd!("ext.presentations.copy", presentations, run_copy),
            cmd!("ext.orders.board", orders, run_board),
            cmd!("ext.orders.invoice", orders, run_invoice),
            cmd!("ext.orders.make", orders, run_make),
            cmd!("ext.orders.get", orders, run_get),
            cmd!("ext.orders.mark", orders, run_mark),
            cmd!("ext.orders.save", orders, run_save),
            cmd!("ext.orders.vendor_save", orders, run_vendor_save),
            cmd!("ext.orders.vendor", orders, run_vendor),
            cmd!("ext.production.board", production, run_board),
            cmd!("ext.production.get", production, run_get),
            cmd!("ext.production.move", production, run_move),
            cmd!("ext.production.in_hands", production, run_in_hands),
            cmd!("ext.production.receive", production, run_receive),
            cmd!("ext.production.deliver", production, run_deliver),
            cmd!("ext.production.delivery_copy", production, run_delivery_copy),
            cmd!("ext.production.cost_add", production, run_cost_add),
            cmd!("ext.production.close", production, run_close),
            cmd!("ext.production.artwork", artwork, run_list),
            cmd!("ext.production.artwork_add", artwork, run_add),
            cmd!("ext.production.artwork_accept", artwork, run_accept),
            cmd!("ext.production.artwork_form", artwork, run_form),
            cmd!("ext.production.artwork_text_save", artwork, run_text_save),
            cmd!("ext.production.tracker", tracker, run_board),
            cmd!("ext.production.tracker_import", tracker, run_import),
            cmd!("ext.production.tracker_export", tracker, run_export),
            cmd!("ext.production.decoration_type", tracker, run_decoration_type),
            cmd!("ext.brief.today", brief, run_today),
            cmd!("ext.import.settings", importer, run_settings),
            cmd!("ext.import.key_save", importer, run_key_save),
            cmd!("ext.import.key_remove", importer, run_key_remove),
            cmd!("ext.import.model_save", importer, run_model_save),
            cmd!("ext.import.read", importer, run_read),
            cmd!("ext.import.vendor_keep", importer, run_vendor_keep),
        ],
        migrations: migrations(),
        // The Hub's Quotes page prices every quote with these rules when it goes for approval.
        pricing: Some(ExtPricing { part: pricing::PART, version: pricing::VERSION, fields: pricing::QUOTE_FIELDS, price: pricing::run_price }),
    }
}

fn main() {
    hub_app_lib::start(Some(hub_app_lib::ClientApp { context: || tauri::generate_context!(), extensions: vec![extension()] }));
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_extension_is_valid() {
        assert!(hub_app_lib::extension::problems(&[super::extension()]).is_empty());
    }
}
