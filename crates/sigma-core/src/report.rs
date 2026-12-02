use crate::stats::AnalysisResult;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn cell_str(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Export one or more AnalysisResult cards to a standalone print-ready HTML report.
pub fn export_report_html(items: &[AnalysisResult], path: &Path) -> Result<(), String> {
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
         pre{background:#0f172a;color:#e2e8f0;padding:10px 12px;border-radius:6px;font-size:12px;overflow-x:auto;}\
         </style></head><body><h1>SigmaStudio — Statistical Analysis Report</h1>",
    );

    for item in items {
        html.push_str("<div class=\"card\">");
        html.push_str(&format!("<h2>{}</h2>", xml_escape(&item.title)));
        html.push_str(&format!(
            "<div class=\"decision\"><strong>Interpretation:</strong> {}</div>",
            xml_escape(&item.decision)
        ));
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
        if !item.r_code.is_empty() {
            html.push_str(&format!(
                "<h4>Equivalent R Code</h4><pre>{}</pre>",
                xml_escape(&item.r_code)
            ));
        }
        if !item.spss_syntax.is_empty() {
            html.push_str(&format!(
                "<h4>Equivalent SPSS Syntax</h4><pre>{}</pre>",
                xml_escape(&item.spss_syntax)
            ));
        }
        html.push_str("</div>");
    }
    html.push_str("</body></html>");

    std::fs::write(path, html).map_err(|e| format!("Failed to write HTML report: {e}"))
}

fn docx_paragraph(text: &str, bold: bool, italic: bool, size_half_pt: usize, color: Option<&str>) -> String {
    let mut rpr = format!("<w:sz w:val=\"{size_half_pt}\"/>");
    if bold { rpr.push_str("<w:b/>"); }
    if italic { rpr.push_str("<w:i/>"); }
    if let Some(c) = color { rpr.push_str(&format!("<w:color w:val=\"{c}\"/>")); }
    format!(
        "<w:p><w:pPr><w:spacing w:after=\"120\"/></w:pPr><w:r><w:rPr>{rpr}</w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
        xml_escape(text)
    )
}

/// Export one or more AnalysisResult cards to a native Microsoft Word (.docx) OpenXML document.
pub fn export_report_docx(items: &[AnalysisResult], path: &Path) -> Result<(), String> {
    let file = File::create(path).map_err(|e| format!("Failed to create .docx file: {e}"))?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    // [Content_Types].xml
    zip.start_file("[Content_Types].xml", opts).map_err(|e| e.to_string())?;
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#,
    )
    .map_err(|e| e.to_string())?;

    // _rels/.rels
    zip.start_file("_rels/.rels", opts).map_err(|e| e.to_string())?;
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#,
    )
    .map_err(|e| e.to_string())?;

    // word/document.xml
    let mut body = String::new();
    body.push_str(&docx_paragraph("SigmaStudio — Statistical Analysis Report", true, false, 34, Some("1D4ED8")));

    for item in items {
        body.push_str(&docx_paragraph(&item.title, true, false, 26, Some("0F172A")));
        body.push_str(&docx_paragraph(&format!("Interpretation: {}", item.decision), false, false, 21, Some("1E293B")));
        if let Some(ref apa) = item.apa {
            body.push_str(&docx_paragraph(&format!("APA 7: {apa}"), false, true, 20, Some("334155")));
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
            // Header row
            body.push_str("<w:tr>");
            for h in &t.headers {
                body.push_str(&format!(
                    "<w:tc><w:tcPr><w:shd w:val=\"clear\" w:fill=\"F1F5F9\"/></w:tcPr>\
                     <w:p><w:r><w:rPr><w:b/><w:sz w:val=\"19\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p></w:tc>",
                    xml_escape(h)
                ));
            }
            body.push_str("</w:tr>");
            // Data rows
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

        if !item.r_code.is_empty() {
            body.push_str(&docx_paragraph("Equivalent R Code:", true, false, 20, Some("475569")));
            for line in item.r_code.lines() {
                body.push_str(&docx_paragraph(line, false, false, 18, Some("334155")));
            }
        }
        if !item.spss_syntax.is_empty() {
            body.push_str(&docx_paragraph("Equivalent SPSS Syntax:", true, false, 20, Some("475569")));
            for line in item.spss_syntax.lines() {
                body.push_str(&docx_paragraph(line, false, false, 18, Some("334155")));
            }
        }
    }

    let doc_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
         <w:body>{body}<w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1080\" w:right=\"1080\" w:bottom=\"1080\" w:left=\"1080\"/></w:sectPr></w:body></w:document>"
    );
    zip.start_file("word/document.xml", opts).map_err(|e| e.to_string())?;
    zip.write_all(doc_xml.as_bytes()).map_err(|e| e.to_string())?;
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}
