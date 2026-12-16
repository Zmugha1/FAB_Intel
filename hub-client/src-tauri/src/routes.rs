//! Where each AI task in FAB Intel runs, by the class of data it touches. Private data stays on
//! this computer and goes to the local model as it is. Pictures come from the owner's OpenAI
//! account from a text prompt alone. Old documents go to OpenAI only with names, contacts and
//! addresses hidden first. Every figure (totals, margins, tax, commission) is computed by code,
//! never by a model. Shown on the Import and OpenAI page and used for the architecture diagram.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Route {
    /// The local Ollama model. Nothing leaves the computer; nothing needs hiding.
    Local,
    /// The owner's OpenAI account, text with names, contacts and addresses hidden and put back.
    OpenAiRedacted,
    /// The owner's OpenAI account, a picture from a redacted text prompt only. No file is sent.
    OpenAiPicture,
    /// No model: code and the owner's own rules.
    Code,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub task: &'static str,
    pub page: &'static str,
    pub data_class: &'static str,
    pub route: Route,
    pub leaves_computer: &'static str,
}

pub const TASKS: &[Task] = &[
    Task { task: "Read a photo of handwritten notes into a draft quote", page: "Import and OpenAI", data_class: "Private: customer, items, prices", route: Route::Local, leaves_computer: "Nothing" },
    Task { task: "Read a receipt photo into the expense log", page: "Expenses and Payments", data_class: "Private: spending, places, people met", route: Route::Local, leaves_computer: "Nothing" },
    Task { task: "Answer questions from her documents", page: "Private Assistant", data_class: "Private: her files", route: Route::Local, leaves_computer: "Nothing" },
    Task { task: "Read an old quote into a draft quote", page: "Import and OpenAI", data_class: "Business: items and prices, customer hidden", route: Route::OpenAiRedacted, leaves_computer: "Text with names, emails, phones, addresses and ZIPs replaced" },
    Task { task: "Read a vendor's purchase order into the vendor directory", page: "Import and OpenAI", data_class: "Business: vendor terms, names hidden", route: Route::OpenAiRedacted, leaves_computer: "Text with names, emails, phones, addresses and ZIPs replaced" },
    Task { task: "Make an artwork concept or mockup", page: "Production, Artwork acceptance", data_class: "Creative: a description of the art", route: Route::OpenAiPicture, leaves_computer: "The written description, names replaced. No file." },
    Task { task: "Price a quote, check margin, holds and tax", page: "Quotes, Quote check", data_class: "Private: cost and margin", route: Route::Code, leaves_computer: "Nothing" },
    Task { task: "Job cost, profit, margin and commission", page: "Job Cost Tracker", data_class: "Private: cost, profit, pay", route: Route::Code, leaves_computer: "Nothing" },
    Task { task: "Import her job cost, vendor and UPS workbooks", page: "Job Cost Tracker, Vendors, UPS Shipping", data_class: "Private: costs and vendors", route: Route::Code, leaves_computer: "Nothing" },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_work_never_leaves_and_pictures_send_no_file() {
        for task in TASKS {
            if task.data_class.starts_with("Private") {
                assert!(matches!(task.route, Route::Local | Route::Code), "{} must stay on this computer", task.task);
                assert_eq!(task.leaves_computer, "Nothing");
            }
            if task.route == Route::OpenAiPicture {
                assert!(task.leaves_computer.contains("No file"));
            }
        }
    }
}
