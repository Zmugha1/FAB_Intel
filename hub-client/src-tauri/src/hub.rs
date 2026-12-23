//! What FAB reads from the Hub's own records, through the client context (contract 5c, 5e).
//! A trait so tests can stand in a fake Hub.

pub use hub_app_lib::extension::{ExtBusiness, ExtContact, ExtInvoice, ExtLine, ExtQuote};

pub trait HubReads {
    fn contact(&self, id: i64) -> Result<ExtContact, String>;
    fn business(&self, id: Option<i64>) -> Result<Option<ExtBusiness>, String>;
    fn invoice(&self, id: i64) -> Result<ExtInvoice, String>;
    fn invoice_ids(&self) -> Result<Vec<i64>, String>;
    fn decision(&self, key: &str) -> Result<Option<String>, String>;
    fn quote(&self, id: i64) -> Result<ExtQuote, String>;
    fn quote_ids(&self) -> Result<Vec<i64>, String>;
}

impl HubReads for hub_app_lib::extension::ExtCtx<'_> {
    fn contact(&self, id: i64) -> Result<ExtContact, String> {
        hub_app_lib::extension::ExtCtx::contact(self, id)
    }
    fn business(&self, id: Option<i64>) -> Result<Option<ExtBusiness>, String> {
        hub_app_lib::extension::ExtCtx::business(self, id)
    }
    fn invoice(&self, id: i64) -> Result<ExtInvoice, String> {
        hub_app_lib::extension::ExtCtx::invoice(self, id)
    }
    fn invoice_ids(&self) -> Result<Vec<i64>, String> {
        hub_app_lib::extension::ExtCtx::invoice_ids(self)
    }
    fn decision(&self, key: &str) -> Result<Option<String>, String> {
        hub_app_lib::extension::ExtCtx::decision(self, key)
    }
    fn quote(&self, id: i64) -> Result<ExtQuote, String> {
        hub_app_lib::extension::ExtCtx::quote(self, id)
    }
    fn quote_ids(&self) -> Result<Vec<i64>, String> {
        hub_app_lib::extension::ExtCtx::quote_ids(self)
    }
}

/// R35p. Recording money in on a Hub invoice, for the payment connectors. Owner only in the Hub.
pub trait HubPay: HubReads {
    fn record_payment(&self, invoice_id: i64, amount: f64, method: &str, paid_on: &str, note: &str) -> Result<ExtInvoice, String>;
}

impl HubPay for hub_app_lib::extension::ExtCtx<'_> {
    fn record_payment(&self, invoice_id: i64, amount: f64, method: &str, paid_on: &str, note: &str) -> Result<ExtInvoice, String> {
        hub_app_lib::extension::ExtCtx::record_payment(self, invoice_id, amount, method, paid_on, note)
    }
}

#[cfg(test)]
pub mod fake {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// A stand-in Hub for tests: one synthetic customer, an optional business, invoices and answers.
    #[derive(Default)]
    pub struct FakeHub {
        pub invoices: Vec<ExtInvoice>,
        pub quotes: Vec<ExtQuote>,
        pub answers: RefCell<HashMap<String, String>>,
        /// Payments recorded through HubPay: invoice id, amount, note.
        pub payments: RefCell<Vec<(i64, f64, String)>>,
    }

    pub fn contact(name: &str) -> ExtContact {
        ExtContact {
            name: name.to_owned(),
            company: "SYNTHETIC Tap".to_owned(),
            email: String::new(),
            phone: String::new(),
            address: String::new(),
            city: "Springfield".to_owned(),
            state: "WI".to_owned(),
            zip: String::new(),
            customer_number: Some("C-0001".to_owned()),
        }
    }

    pub fn line(label: &str, qty: f64, cost: f64, price: f64) -> ExtLine {
        ExtLine { label: label.to_owned(), kind: "product".to_owned(), qty, unit_cost: cost, unit_price: price, taxable: true, description: String::new(), optional: false }
    }

    pub fn invoice(id: i64, number: &str, lines: Vec<ExtLine>) -> ExtInvoice {
        let total = lines.iter().map(|l| l.qty * l.unit_price).sum();
        let cost = lines.iter().map(|l| l.qty * l.unit_cost).sum();
        ExtInvoice {
            id,
            number: number.to_owned(),
            quote_number: Some("Q-0001".to_owned()),
            parent_number: None,
            title: "SYNTHETIC opening".to_owned(),
            status: "open".to_owned(),
            contact_id: 1,
            business_id: None,
            lines,
            total,
            cost,
            paid: 0.0,
            balance: total,
            follow_ups: vec![],
            discount: 0.0,
            due_date: String::new(),
            created_at: 1_765_800_000,
            extras: 0.0,
        }
    }

    pub fn quote(id: i64, number: &str, status: &str, total: f64, sent_at: Option<i64>) -> ExtQuote {
        ExtQuote {
            id,
            number: number.to_owned(),
            title: "SYNTHETIC opening".to_owned(),
            status: status.to_owned(),
            contact_id: Some(1),
            business_id: None,
            lines: vec![],
            subtotal: total,
            discount: 0.0,
            total,
            sent_at,
        }
    }

    impl HubReads for FakeHub {
        fn contact(&self, id: i64) -> Result<ExtContact, String> {
            if id == 1 { Ok(contact("SYNTHETIC Buyer")) } else { Err("That customer is not in the list.".to_owned()) }
        }
        fn business(&self, id: Option<i64>) -> Result<Option<ExtBusiness>, String> {
            Ok(id.filter(|id| *id == 1).map(|_| ExtBusiness { name: "SYNTHETIC Merch".to_owned(), logo_mime: String::new(), logo: vec![], address: "1 SYNTHETIC St\nSometown, WI 00000".to_owned(), phone: String::new(), email: String::new(), website: String::new(), letterhead_mime: String::new(), letterhead: vec![] }))
        }
        fn invoice(&self, id: i64) -> Result<ExtInvoice, String> {
            self.invoices.iter().find(|invoice| invoice.id == id).cloned().ok_or_else(|| "That invoice is not in the list.".to_owned())
        }
        fn invoice_ids(&self) -> Result<Vec<i64>, String> {
            Ok(self.invoices.iter().map(|invoice| invoice.id).collect())
        }
        fn decision(&self, key: &str) -> Result<Option<String>, String> {
            Ok(self.answers.borrow().get(key).cloned())
        }
        fn quote(&self, id: i64) -> Result<ExtQuote, String> {
            self.quotes.iter().find(|quote| quote.id == id).cloned().ok_or_else(|| "That quote is not in the list.".to_owned())
        }
        fn quote_ids(&self) -> Result<Vec<i64>, String> {
            Ok(self.quotes.iter().map(|quote| quote.id).collect())
        }
    }

    impl HubPay for FakeHub {
        fn record_payment(&self, invoice_id: i64, amount: f64, _method: &str, _paid_on: &str, note: &str) -> Result<ExtInvoice, String> {
            let mut invoice = self.invoice(invoice_id)?;
            let before: f64 = self.payments.borrow().iter().filter(|p| p.0 == invoice_id).map(|p| p.1).sum();
            if amount <= 0.0 || amount > invoice.balance - before + 0.005 {
                return Err(format!("That is more than the balance of ${:.2}.", invoice.balance - before));
            }
            self.payments.borrow_mut().push((invoice_id, amount, note.to_owned()));
            invoice.paid = before + amount;
            invoice.balance -= invoice.paid;
            if invoice.balance <= 0.005 {
                invoice.status = "paid".to_owned();
            }
            Ok(invoice)
        }
    }
}
