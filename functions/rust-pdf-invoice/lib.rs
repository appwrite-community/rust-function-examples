use base64::Engine;
use openruntimes::{Context, Response};
use printpdf::{BuiltinFont, Mm, PdfDocument};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::io::BufWriter;

#[derive(Deserialize)]
struct LineItem {
    description: String,
    quantity: f64,
    unit_price: f64,
}

#[derive(Deserialize)]
struct Invoice {
    invoice_number: String,
    customer_name: String,
    customer_email: String,
    items: Vec<LineItem>,
}

pub fn main(mut context: Context) -> Response {
    if context.req.method != "POST" {
        return context.res.text(
            "POST a JSON invoice with `invoice_number`, `customer_name`, `customer_email`, and `items` (each with `description`, `quantity`, `unit_price`).",
            None,
            None,
        );
    }

    let body = context.req.body_json().unwrap_or(serde_json::Value::Null);
    let invoice: Invoice = match serde_json::from_value(body) {
        Ok(inv) => inv,
        Err(e) => return error_response(&context, 400, &format!("Invalid invoice payload: {}", e)),
    };

    let pdf_bytes = match render_invoice(&invoice) {
        Ok(b) => b,
        Err(e) => return error_response(&context, 500, &e),
    };

    context.log(format!(
        "Rendered invoice {} ({} items, {} bytes)",
        invoice.invoice_number,
        invoice.items.len(),
        pdf_bytes.len()
    ));

    let mut headers = HashMap::new();
    headers.insert("content-type".to_string(), "application/json".to_string());
    context.res.json(
        json!({
            "invoice_number": invoice.invoice_number,
            "bytes": pdf_bytes.len(),
            "pdf": base64::engine::general_purpose::STANDARD.encode(&pdf_bytes),
        }),
        None,
        Some(headers),
    )
}

fn render_invoice(inv: &Invoice) -> Result<Vec<u8>, String> {
    let (doc, page1, layer1) =
        PdfDocument::new("Invoice", Mm(210.0), Mm(297.0), "layer 1");
    let layer = doc.get_page(page1).get_layer(layer1);
    let font = doc
        .add_builtin_font(BuiltinFont::HelveticaBold)
        .map_err(|e| format!("Font load failed: {}", e))?;
    let regular = doc
        .add_builtin_font(BuiltinFont::Helvetica)
        .map_err(|e| format!("Font load failed: {}", e))?;

    layer.use_text(
        format!("Invoice #{}", inv.invoice_number),
        24.0,
        Mm(20.0),
        Mm(270.0),
        &font,
    );
    layer.use_text(
        format!("Bill to: {}", inv.customer_name),
        12.0,
        Mm(20.0),
        Mm(255.0),
        &regular,
    );
    layer.use_text(&inv.customer_email, 12.0, Mm(20.0), Mm(248.0), &regular);

    layer.use_text("Description", 12.0, Mm(20.0), Mm(225.0), &font);
    layer.use_text("Qty", 12.0, Mm(120.0), Mm(225.0), &font);
    layer.use_text("Unit", 12.0, Mm(140.0), Mm(225.0), &font);
    layer.use_text("Total", 12.0, Mm(170.0), Mm(225.0), &font);

    let mut y = 215.0;
    let mut grand_total = 0.0;
    for item in &inv.items {
        let line_total = item.quantity * item.unit_price;
        grand_total += line_total;
        layer.use_text(&item.description, 11.0, Mm(20.0), Mm(y), &regular);
        layer.use_text(format!("{}", item.quantity), 11.0, Mm(120.0), Mm(y), &regular);
        layer.use_text(format!("${:.2}", item.unit_price), 11.0, Mm(140.0), Mm(y), &regular);
        layer.use_text(format!("${:.2}", line_total), 11.0, Mm(170.0), Mm(y), &regular);
        y -= 8.0;
    }

    layer.use_text(
        format!("Total: ${:.2}", grand_total),
        14.0,
        Mm(140.0),
        Mm(y - 10.0),
        &font,
    );

    let mut buf = BufWriter::new(Vec::new());
    doc.save(&mut buf)
        .map_err(|e| format!("PDF save failed: {}", e))?;
    buf.into_inner()
        .map_err(|e| format!("Buffer flush failed: {}", e))
}

fn error_response(context: &Context, code: u16, message: &str) -> Response {
    context.error(message);
    context.res.json(
        json!({ "ok": false, "error": message }),
        Some(code),
        None,
    )
}
