use crate::stats::AnalysisResult;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

/// Analysis card paired with optional base64-encoded PNG snapshots matching `analysis.charts`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportItem {
    #[serde(flatten)]
    pub analysis: AnalysisResult,
    #[serde(default)]
    pub chart_images: Vec<Option<String>>,
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        // Strip illegal XML 1.0 control characters so Word never flags .docx as corrupt
        if c < '\u{20}' && !matches!(c, '\t' | '\n' | '\r') {
            continue;
        }
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn cell_str(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn strip_data_url_prefix(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(idx) = trimmed.find("base64,") {
        &trimmed[idx + 7..]
    } else {
        trimmed
    }
}

/// Pure-Rust, panic-free standard Base64 decoder (ignores ASCII whitespace; rejects mid-stream padding).
fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = [0u8; 4];
    let mut count = 0usize;
    let mut pad = 0usize;
    let mut finished = false;

    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if finished {
            return None;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                pad += 1;
                if pad > 2 {
                    return None;
                }
                0
            }
            _ => return None,
        };
        if pad > 0 && b != b'=' {
            return None;
        }
        buf[count] = val;
        count += 1;
        if count == 4 {
            out.push((buf[0] << 2) | (buf[1] >> 4));
            if pad < 2 {
                out.push((buf[1] << 4) | (buf[2] >> 2));
            }
            if pad < 1 {
                out.push((buf[2] << 6) | buf[3]);
            }
            if pad > 0 {
                finished = true;
            }
            count = 0;
            pad = 0;
        }
    }
    if count != 0 {
        return None;
    }
    Some(out)
}

/// Verify PNG signature + IHDR and return (width_px, height_px).
fn parse_png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    const PNG_SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
    if bytes.len() < 24 || bytes[0..8] != PNG_SIG || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if w == 0 || h == 0 {
        return None;
    }
    Some((w, h))
}

fn sanitize_b64_png(raw: &str) -> Option<(String, Vec<u8>, u32, u32)> {
    let b64_clean: String = strip_data_url_prefix(raw)
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    if b64_clean.is_empty() {
        return None;
    }
    let bytes = decode_base64(&b64_clean)?;
    let (w, h) = parse_png_dimensions(&bytes)?;
    Some((b64_clean, bytes, w, h))
}

/// Export one or more AnalysisResult cards to a standalone print-ready HTML report.
pub fn export_report_html(items: &[AnalysisResult], path: &Path) -> Result<(), String> {
    let wrapped: Vec<ReportItem> = items
        .iter()
        .cloned()
        .map(|analysis| ReportItem {
            analysis,
            chart_images: Vec::new(),
        })
        .collect();
    export_report_html_rich(&wrapped, path)
}

/// Render AnalysisResult cards with optional embedded PNG charts to a standalone HTML report string.
pub fn export_report_html_string(items: &[ReportItem]) -> String {
    let mut html = String::from(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"UTF-8\">\
         <title>SigmaStudio Statistical Report</title>\
         <style>\
         body{font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;max-width:960px;margin:32px auto;padding:0 20px;color:#1e293b;line-height:1.5;}\
         h1{border-bottom:2px solid #2563eb;padding-bottom:8px;color:#0f172a;}\
         .card{border:1px solid #cbd5e1;border-radius:10px;padding:18px 22px;margin:20px 0;background:#fff;page-break-inside:avoid;}\
         .decision{background:#eff6ff;border-left:4px solid #2563eb;padding:10px 14px;border-radius:6px;margin:10px 0;}\
         .apa{background:#f8fafc;border:1px solid #e2e8f0;padding:9px 12px;border-radius:6px;font-style:italic;margin:10px 0;}\
         table{width:100%;border-collapse:collapse;margin:12px 0;font-size:13px;border-top:2px solid #0f172a;border-bottom:2px solid #0f172a;}\
         th{background:#f1f5f9;text-align:left;padding:7px 9px;border-bottom:1px solid #94a3b8;}\
         td{padding:6px 9px;border-bottom:1px solid #e2e8f0;font-variant-numeric:tabular-nums;}\
         figure.chart-fig{margin:16px 0;text-align:center;page-break-inside:avoid;}\
         figure.chart-fig img{max-width:100%;height:auto;border:1px solid #e2e8f0;border-radius:8px;background:#fff;}\
         figure.chart-fig figcaption{font-size:12px;color:#475569;margin-top:6px;}\
         pre{background:#0f172a;color:#e2e8f0;padding:10px 12px;border-radius:6px;font-size:12px;overflow-x:auto;}\
         </style></head><body><h1>SigmaStudio — Statistical Analysis Report</h1>",
    );

    for r_item in items {
        let item = &r_item.analysis;
        html.push_str("<div class=\"card\">");
        html.push_str(&format!("<h2>{}</h2>", xml_escape(&item.title)));
        html.push_str(&format!(
            "<div class=\"decision\"><strong>Interpretation:</strong> {}</div>",
            xml_escape(&item.decision)
        ));
        if let Some(ref sn) = item.sample_note {
            html.push_str(&format!(
                "<p style=\"font-size:12px;color:#475569;margin:6px 0 8px;\">{}</p>",
                xml_escape(sn)
            ));
        }
        if let Some(ref apa) = item.apa {
            html.push_str(&format!(
                "<div class=\"apa\"><strong>APA 7:</strong> {}</div>",
                xml_escape(apa)
            ));
        }
        for t in &item.tables {
            html.push_str(&format!("<h3>{}</h3><table><thead><tr>", xml_escape(&t.caption)));
            for h in &t.headers {
                html.push_str(&format!("<th>{}</th>", xml_escape(h)));
            }
            html.push_str("</tr></thead><tbody>");
            for row in &t.rows {
                html.push_str("<tr>");
                for val in row {
                    html.push_str(&format!("<td>{}</td>", xml_escape(&cell_str(val))));
                }
                html.push_str("</tr>");
            }
            html.push_str("</tbody></table>");
        }
        for (ci, maybe_b64) in r_item.chart_images.iter().enumerate() {
            if let Some(raw_b64) = maybe_b64 {
                if let Some((clean_b64, _bytes, _w, _h)) = sanitize_b64_png(raw_b64) {
                    let cap = item
                        .charts
                        .get(ci)
                        .map(|c| c.title.as_str())
                        .unwrap_or("Figure");
                    html.push_str(&format!(
                        "<figure class=\"chart-fig\"><img src=\"data:image/png;base64,{clean_b64}\" alt=\"{}\" /><figcaption>{}</figcaption></figure>",
                        xml_escape(cap),
                        xml_escape(cap)
                    ));
                }
            }
        }
        if !item.r_code.is_empty() {
            html.push_str(&format!(
                "<h4>Equivalent R Code</h4><pre>{}</pre>",
                xml_escape(&item.r_code)
            ));
        }
        if !item.spss_syntax.is_empty() {
            html.push_str(&format!(
                "<h4>Equivalent Command Syntax</h4><pre>{}</pre>",
                xml_escape(&item.spss_syntax)
            ));
        }
        html.push_str("</div>");
    }
    html.push_str("</body></html>");
    html
}

/// Export AnalysisResult cards with optional embedded PNG charts to a standalone HTML report.
pub fn export_report_html_rich(items: &[ReportItem], path: &Path) -> Result<(), String> {
    let html = export_report_html_string(items);
    std::fs::write(path, html).map_err(|e| format!("Failed to write HTML report: {e}"))
}

fn docx_paragraph(
    text: &str,
    bold: bool,
    italic: bool,
    size_half_pt: usize,
    color: Option<&str>,
) -> String {
    let mut rpr = format!("<w:sz w:val=\"{size_half_pt}\"/>");
    if bold {
        rpr.push_str("<w:b/>");
    }
    if italic {
        rpr.push_str("<w:i/>");
    }
    if let Some(c) = color {
        rpr.push_str(&format!("<w:color w:val=\"{c}\"/>"));
    }
    format!(
        "<w:p><w:pPr><w:spacing w:after=\"120\"/></w:pPr><w:r><w:rPr>{rpr}</w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
        xml_escape(text)
    )
}

fn docx_image_paragraph(rel_id: &str, doc_pr_id: usize, pic_pr_id: usize, name: &str, cx: u64, cy: u64) -> String {
    let safe_name = xml_escape(name);
    format!(
        "<w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"120\" w:after=\"120\"/></w:pPr>\
         <w:r><w:drawing>\
         <wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">\
         <wp:extent cx=\"{cx}\" cy=\"{cy}\"/>\
         <wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/>\
         <wp:docPr id=\"{doc_pr_id}\" name=\"{safe_name}\"/>\
         <wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr>\
         <a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
         <pic:pic>\
         <pic:nvPicPr><pic:cNvPr id=\"{pic_pr_id}\" name=\"{safe_name}\"/><pic:cNvPicPr/></pic:nvPicPr>\
         <pic:blipFill><a:blip r:embed=\"{rel_id}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
         <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>\
         <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr>\
         </pic:pic></a:graphicData></a:graphic>\
         </wp:inline></w:drawing></w:r></w:p>"
    )
}

/// Export one or more AnalysisResult cards to a native Microsoft Word (.docx) OpenXML document.
pub fn export_report_docx(items: &[AnalysisResult], path: &Path) -> Result<(), String> {
    let wrapped: Vec<ReportItem> = items
        .iter()
        .cloned()
        .map(|analysis| ReportItem {
            analysis,
            chart_images: Vec::new(),
        })
        .collect();
    export_report_docx_rich(&wrapped, path)
}

/// Build a native Microsoft Word (.docx) OpenXML document in memory and return its bytes.
pub fn export_report_docx_bytes(items: &[ReportItem]) -> Result<Vec<u8>, String> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let stored_opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);

    let mut media_files: Vec<(String, String, Vec<u8>)> = Vec::new(); // (rId, media/chartN.png, bytes)
    let mut body = String::new();
    body.push_str(&docx_paragraph(
        "SigmaStudio — Statistical Analysis Report",
        true,
        false,
        34,
        Some("1D4ED8"),
    ));

    let mut img_seq = 0usize;
    const MAX_CX_EMU: u64 = 5_669_280; // ~6.2 inches
    const MAX_CY_EMU: u64 = 4_389_120; // ~4.8 inches

    for r_item in items {
        let item = &r_item.analysis;
        body.push_str(&docx_paragraph(&item.title, true, false, 26, Some("0F172A")));
        body.push_str(&docx_paragraph(
            &format!("Interpretation: {}", item.decision),
            false,
            false,
            21,
            Some("1E293B"),
        ));
        if let Some(ref sn) = item.sample_note {
            body.push_str(&docx_paragraph(sn, false, false, 18, Some("475569")));
        }
        if let Some(ref apa) = item.apa {
            body.push_str(&docx_paragraph(
                &format!("APA 7: {apa}"),
                false,
                true,
                20,
                Some("334155"),
            ));
        }

        for t in &item.tables {
            body.push_str(&docx_paragraph(&t.caption, true, false, 22, Some("0F172A")));
            body.push_str(
                "<w:tbl><w:tblPr><w:tblW w:w=\"9000\" w:type=\"dxa\"/>\
                 <w:tblBorders>\
                 <w:top w:val=\"single\" w:sz=\"12\" w:color=\"0F172A\"/>\
                 <w:bottom w:val=\"single\" w:sz=\"12\" w:color=\"0F172A\"/>\
                 <w:insideH w:val=\"single\" w:sz=\"4\" w:color=\"CBD5E1\"/>\
                 </w:tblBorders></w:tblPr>",
            );
            body.push_str("<w:tr>");
            for h in &t.headers {
                body.push_str(&format!(
                    "<w:tc><w:tcPr><w:shd w:val=\"clear\" w:fill=\"F1F5F9\"/></w:tcPr>\
                     <w:p><w:r><w:rPr><w:b/><w:sz w:val=\"19\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p></w:tc>",
                    xml_escape(h)
                ));
            }
            body.push_str("</w:tr>");
            for row in &t.rows {
                body.push_str("<w:tr>");
                for val in row {
                    body.push_str(&format!(
                        "<w:tc><w:p><w:r><w:rPr><w:sz w:val=\"19\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p></w:tc>",
                        xml_escape(&cell_str(val))
                    ));
                }
                body.push_str("</w:tr>");
            }
            body.push_str("</w:tbl>");
            body.push_str(&docx_paragraph("", false, false, 16, None));
        }

        for (ci, maybe_b64) in r_item.chart_images.iter().enumerate() {
            if let Some(raw_b64) = maybe_b64 {
                if let Some((_clean, png_bytes, w_px, h_px)) = sanitize_b64_png(raw_b64) {
                    img_seq += 1;
                    let rel_id = format!("rIdImg{img_seq}");
                    let target = format!("media/chart{img_seq}.png");
                    let mut cx = MAX_CX_EMU;
                    let mut cy = (cx as u128 * h_px as u128 / w_px as u128) as u64;
                    if cy > MAX_CY_EMU {
                        cy = MAX_CY_EMU;
                        cx = (cy as u128 * w_px as u128 / h_px as u128) as u64;
                    }
                    let cap = item
                        .charts
                        .get(ci)
                        .map(|c| c.title.as_str())
                        .unwrap_or("Statistical Chart");
                    body.push_str(&docx_image_paragraph(&rel_id, img_seq * 2 + 10, img_seq * 2 + 11, cap, cx.max(914_400), cy.max(914_400)));
                    body.push_str(&docx_paragraph(cap, false, true, 18, Some("475569")));
                    media_files.push((rel_id, target, png_bytes));
                }
            }
        }

        if !item.r_code.is_empty() {
            body.push_str(&docx_paragraph("Equivalent R Code:", true, false, 20, Some("475569")));
            for line in item.r_code.lines() {
                body.push_str(&docx_paragraph(line, false, false, 18, Some("334155")));
            }
        }
        if !item.spss_syntax.is_empty() {
            body.push_str(&docx_paragraph("Equivalent Command Syntax:", true, false, 20, Some("475569")));
            for line in item.spss_syntax.lines() {
                body.push_str(&docx_paragraph(line, false, false, 18, Some("334155")));
            }
        }
    }

    // [Content_Types].xml
    zip.start_file("[Content_Types].xml", opts).map_err(|e| e.to_string())?;
    let png_ct = if media_files.is_empty() {
        ""
    } else {
        "\n  <Default Extension=\"png\" ContentType=\"image/png\"/>"
    };
    let content_types = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\n\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>{png_ct}\n\
         <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\n\
         </Types>"
    );
    zip.write_all(content_types.as_bytes()).map_err(|e| e.to_string())?;

    // _rels/.rels
    zip.start_file("_rels/.rels", opts).map_err(|e| e.to_string())?;
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#,
    )
    .map_err(|e| e.to_string())?;

    // word/_rels/document.xml.rels (always valid even if empty, required when images exist)
    let mut doc_rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n",
    );
    for (rel_id, target, bytes) in &media_files {
        doc_rels.push_str(&format!(
            "  <Relationship Id=\"{rel_id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"{target}\"/>\n"
        ));
        let zip_path = format!("word/{target}");
        zip.start_file(zip_path, stored_opts).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())?;
    }
    doc_rels.push_str("</Relationships>");
    zip.start_file("word/_rels/document.xml.rels", opts)
        .map_err(|e| e.to_string())?;
    zip.write_all(doc_rels.as_bytes()).map_err(|e| e.to_string())?;

    // word/document.xml
    let doc_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
         xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
         xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
         xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
         <w:body>{body}<w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1080\" w:right=\"1080\" w:bottom=\"1080\" w:left=\"1080\"/></w:sectPr></w:body></w:document>"
    );
    zip.start_file("word/document.xml", opts).map_err(|e| e.to_string())?;
    zip.write_all(doc_xml.as_bytes()).map_err(|e| e.to_string())?;
    let cursor = zip.finish().map_err(|e| e.to_string())?;
    Ok(cursor.into_inner())
}

/// Export AnalysisResult cards with optional embedded PNG charts to a native Microsoft Word (.docx).
pub fn export_report_docx_rich(items: &[ReportItem], path: &Path) -> Result<(), String> {
    let bytes = export_report_docx_bytes(items)?;
    let mut file = File::create(path).map_err(|e| format!("Failed to create .docx file: {e}"))?;
    file.write_all(&bytes)
        .map_err(|e| format!("Failed to write .docx file: {e}"))?;
    Ok(())
}

/// Validate a base64 / data-URL PNG payload and return verified `(png_bytes, width_px, height_px)`.
pub fn validate_chart_png_base64(raw_b64: &str) -> Result<(Vec<u8>, u32, u32), String> {
    if raw_b64.len() > 68_000_000 {
        return Err("PNG export payload exceeds 50 MB limit.".into());
    }
    let (_clean, png_bytes, w, h) =
        sanitize_b64_png(raw_b64).ok_or_else(|| "Invalid or corrupted PNG data.".to_string())?;
    Ok((png_bytes, w, h))
}

/// Validate a base64 / data-URL PNG payload and write verified PNG bytes to disk.
pub fn save_chart_png_base64(raw_b64: &str, path: &Path) -> Result<(u32, u32), String> {
    let (png_bytes, w, h) = validate_chart_png_base64(raw_b64)?;
    std::fs::write(path, &png_bytes).map_err(|e| format!("Failed to write PNG file: {e}"))?;
    Ok((w, h))
}

/// Validate an SVG XML document (blocking active scripts/handlers) and return the SVG slice.
pub fn validate_chart_svg(svg_xml: &str) -> Result<&str, String> {
    if svg_xml.len() > 20_000_000 {
        return Err("SVG export payload exceeds 20 MB limit.".into());
    }
    let trimmed = svg_xml.trim();
    if !(trimmed.starts_with("<svg") || trimmed.starts_with("<?xml")) || !trimmed.contains("</svg>") {
        return Err("Invalid SVG markup.".into());
    }
    let lower = trimmed.to_ascii_lowercase();
    for forbidden in [
        "<script",
        "<foreignobject",
        "javascript:",
        "onload=",
        "onerror=",
        "onclick=",
        "onmouseover=",
    ] {
        if lower.contains(forbidden) {
            return Err(format!(
                "Refusing to write SVG containing disallowed active content ({forbidden})."
            ));
        }
    }
    Ok(svg_xml)
}

/// Validate an SVG XML document (blocking embedded `<script>` tags) and write UTF-8 bytes to disk.
pub fn save_chart_svg(svg_xml: &str, path: &Path) -> Result<usize, String> {
    let valid = validate_chart_svg(svg_xml)?;
    std::fs::write(path, valid.as_bytes()).map_err(|e| format!("Failed to write SVG file: {e}"))?;
    Ok(valid.len())
}
