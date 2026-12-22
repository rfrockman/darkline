//! End-to-end CLI and MCP integration tests for the BETAALD invoice stamp.

use crate::common::*;
use lopdf::{Dictionary, Document, Object, Stream, dictionary};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// Build an independent PDF fixture via lopdf with one page per MediaBox and zero annotations.
fn invoice_pdf(dir: &Path, name: &str, mediaboxes: &[[f64; 4]]) -> PathBuf {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let font = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let resources = doc.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font },
    });
    let mut kids = Vec::new();
    for (i, mb) in mediaboxes.iter().enumerate() {
        let body = format!("BT /F1 12 Tf 72 700 Td (Factuur pagina {}) Tj ET\n", i + 1);
        let contents = doc.add_object(Stream::new(Dictionary::new(), body.into_bytes()));
        let page = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![Object::Real(mb[0] as f32), Object::Real(mb[1] as f32), Object::Real(mb[2] as f32), Object::Real(mb[3] as f32)],
            "Contents" => contents,
            "Resources" => resources,
        });
        kids.push(Object::Reference(page));
    }
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! {
        "Type" => "Pages",
        "Count" => mediaboxes.len() as i64,
        "Kids" => kids,
    }));
    let catalog = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog);
    let path = dir.join(name);
    doc.save(&path).unwrap();
    path
}

fn resolve_dict<'a>(doc: &'a Document, obj: &'a Object) -> Option<&'a Dictionary> {
    match obj {
        Object::Dictionary(d) => Some(d),
        Object::Reference(r) => doc.get_dictionary(*r).ok(),
        _ => None,
    }
}

fn obj_f64(obj: &Object) -> Option<f64> {
    match obj {
        Object::Real(v) => Some(*v as f64),
        Object::Integer(v) => Some(*v as f64),
        _ => None,
    }
}

/// Independently inspect `path` via lopdf to verify every page has the BETAALD content-stream
/// stamp (text, rounded rect, ExtGState alpha, Helvetica-Bold, expected centers) and zero annotations.
fn assert_stamped_pdf(path: &Path, expected_centers: &[(&str, &str)]) {
    let doc = Document::load(path).expect("lopdf opens stamped PDF");
    let pages = doc.get_pages();
    assert_eq!(pages.len(), expected_centers.len(), "unexpected page count in {}", path.display());

    for (idx, ((_page_num, &page_id), &(cx, cy))) in pages.iter().zip(expected_centers.iter()).enumerate() {
        let page_dict = doc.get_dictionary(page_id).expect("page dict");

        // Must NOT add any PDF annotations.
        if let Ok(annots) = page_dict.get(b"Annots") {
            let arr = match annots {
                Object::Array(a) => Some(a.as_slice()),
                Object::Reference(r) => doc.get_object(*r).ok().and_then(|o| o.as_array().ok()).map(Vec::as_slice),
                _ => None,
            };
            assert!(arr.is_some_and(|a| a.is_empty()), "page {} has annotations", idx + 1);
        }

        let content_bytes = doc.get_page_content(page_id);
        let content = String::from_utf8_lossy(&content_bytes);

        let expected_cm = format!("0.9511 0.309 -0.309 0.9511 {cx} {cy} cm");
        assert!(content.contains(&expected_cm), "page {} missing `{expected_cm}` in:\n{content}", idx + 1);
        assert!(content.contains("(BETAALD) Tj"), "page {} missing BETAALD text", idx + 1);
        assert!(content.contains("96 Tf"), "page {} missing 96 pt font size", idx + 1);
        assert!(content.contains("0.8 0 0 rg"), "page {} missing text fill color", idx + 1);
        assert!(content.contains("0.72 0 0 RG"), "page {} missing stroke color", idx + 1);
        assert!(content.contains("3 w"), "page {} missing line width 3", idx + 1);
        assert!(content.contains(" h S"), "page {} missing stroke-only closed path", idx + 1);
        assert!(content.matches(" c ").count() + content.matches(" c\n").count() >= 4, "page {} missing 4 Bezier corners", idx + 1);

        let res = resolve_dict(&doc, page_dict.get(b"Resources").expect("page resources")).expect("resources dict");
        let fonts = resolve_dict(&doc, res.get(b"Font").expect("Font resource")).expect("Font dict");
        let has_helv_bold = fonts.iter().any(|(_, v)| {
            resolve_dict(&doc, v)
                .and_then(|d| d.get(b"BaseFont").ok())
                .and_then(|o| o.as_name().ok())
                == Some(b"Helvetica-Bold")
        });
        assert!(has_helv_bold, "page {} missing Helvetica-Bold font resource", idx + 1);

        let gstates = resolve_dict(&doc, res.get(b"ExtGState").expect("ExtGState resource")).expect("ExtGState dict");
        let has_alpha = gstates.iter().any(|(_, v)| {
            let Some(gd) = resolve_dict(&doc, v) else { return false };
            let ca = gd.get(b"ca").ok().and_then(obj_f64);
            let cap_ca = gd.get(b"CA").ok().and_then(obj_f64);
            ca.is_some_and(|v| (v - 0.38).abs() < 1e-3) && cap_ca.is_some_and(|v| (v - 0.55).abs() < 1e-3)
        });
        assert!(has_alpha, "page {} missing ExtGState /ca 0.38 /CA 0.55", idx + 1);
    }
}

fn mcp_request(dir: &Path, msg: Value) -> Value {
    let o = run_stdin(&["mcp", "--root", s(dir)], format!("{msg}\n").as_bytes());
    assert!(o.status.success(), "mcp failed: {}", String::from_utf8_lossy(&o.stderr));
    let out = String::from_utf8(o.stdout).unwrap();
    let line = out.lines().find(|l| !l.trim().is_empty()).expect("mcp reply line");
    serde_json::from_str(line).expect("valid JSON-RPC reply")
}

#[test]
fn cli_stamp_betaald_single_and_multi_page() {
    let d = tmp("cli-stamp-betaald");

    // --help documents both `stamp-betaald` and `stamp --betaald`.
    let root_help = ok(&["--help"]);
    assert!(root_help.contains("stamp-betaald"), "root --help missing stamp-betaald:\n{root_help}");
    let sub_help = ok(&["stamp-betaald", "--help"]);
    assert!(sub_help.contains("BETAALD"), "stamp-betaald --help missing BETAALD:\n{sub_help}");
    let stamp_help = ok(&["stamp", "--help"]);
    assert!(stamp_help.contains("--betaald"), "stamp --help missing --betaald:\n{stamp_help}");

    // Single-page PDF via `stamp-betaald`.
    let single_in = invoice_pdf(&d, "single.pdf", &[[0.0, 0.0, 595.0, 842.0]]);
    let single_out = d.join("single-betaald.pdf");
    let rep = json(&["stamp-betaald", s(&single_in), "-o", s(&single_out)]);
    assert_eq!(rep["details"]["stamped_pages"], 1);
    assert_stamped_pdf(&single_out, &[("297.5", "421")]);

    // Multi-page PDF (including non-zero MediaBox origin) via `stamp-betaald`.
    let multi_in = invoice_pdf(&d, "multi.pdf", &[
        [0.0, 0.0, 612.0, 792.0],
        [0.0, 0.0, 595.0, 842.0],
        [40.0, 60.0, 640.0, 860.0],
    ]);
    let multi_out = d.join("multi-betaald.pdf");
    let rep = json(&["stamp-betaald", s(&multi_in), "-o", s(&multi_out)]);
    assert_eq!(rep["details"]["stamped_pages"], 3);
    assert_stamped_pdf(&multi_out, &[("306", "396"), ("297.5", "421"), ("340", "460")]);

    // `stamp --betaald` produces the same content-stream stamp.
    let via_flag = d.join("via-flag.pdf");
    let rep = json(&["stamp", "--betaald", s(&multi_in), "-o", s(&via_flag)]);
    assert_eq!(rep["details"]["stamped_pages"], 3);
    assert_stamped_pdf(&via_flag, &[("306", "396"), ("297.5", "421"), ("340", "460")]);

    // Text extraction confirms BETAALD appears on every page.
    let pages = json_lines(&["text", s(&multi_out)]);
    assert_eq!(pages.len(), 3);
    for (i, p) in pages.iter().enumerate() {
        let t = p["text"].as_str().unwrap_or("");
        assert!(t.contains("BETAALD"), "page {} text missing BETAALD: {t:?}", i + 1);
    }
}

#[test]
fn mcp_stamp_betaald_tools_list_and_call() {
    let d = tmp("mcp-stamp-betaald");

    // `tools/list` exposes `stamp_betaald` and `content` includes `op: "stamp_betaald"`.
    let list_reply = mcp_request(&d, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    let tools = list_reply["result"]["tools"].as_array().expect("tools array");
    let betaald_tool = tools.iter().find(|t| t["name"] == "stamp_betaald").expect("stamp_betaald tool in tools/list");
    assert_eq!(betaald_tool["annotations"]["readOnlyHint"], false);
    assert_eq!(betaald_tool["annotations"]["destructiveHint"], true);

    let content_tool = tools.iter().find(|t| t["name"] == "content").expect("content tool in tools/list");
    let content_ops = content_tool["inputSchema"]["properties"]["op"]["enum"].as_array().expect("content ops");
    assert!(content_ops.iter().any(|v| v == "stamp_betaald"), "content tool missing stamp_betaald op: {content_ops:?}");

    // Single-page PDF via `stamp_betaald` MCP tool.
    let single_in = invoice_pdf(&d, "mcp-single.pdf", &[[0.0, 0.0, 595.0, 842.0]]);
    let single_out = d.join("mcp-single-out.pdf");
    let r = mcp_request(&d, json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "stamp_betaald",
            "arguments": {"file": s(&single_in), "output": s(&single_out)}
        }
    }));
    assert_ne!(r["result"]["isError"], true, "stamp_betaald single call failed: {r}");
    assert_stamped_pdf(&single_out, &[("297.5", "421")]);

    // Multi-page PDF via `stamp_betaald` MCP tool.
    let multi_in = invoice_pdf(&d, "mcp-multi.pdf", &[
        [0.0, 0.0, 612.0, 792.0],
        [20.0, 30.0, 620.0, 830.0],
    ]);
    let multi_out = d.join("mcp-multi-out.pdf");
    let r = mcp_request(&d, json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "stamp_betaald",
            "arguments": {"file": s(&multi_in), "output": s(&multi_out)}
        }
    }));
    assert_ne!(r["result"]["isError"], true, "stamp_betaald multi call failed: {r}");
    assert_stamped_pdf(&multi_out, &[("306", "396"), ("320", "430")]);

    // Multi-page PDF via `content` tool with `op: "stamp_betaald"`.
    let via_content = d.join("mcp-content-out.pdf");
    let r = mcp_request(&d, json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/call",
        "params": {
            "name": "content",
            "arguments": {"op": "stamp_betaald", "file": s(&multi_in), "output": s(&via_content)}
        }
    }));
    assert_ne!(r["result"]["isError"], true, "content stamp_betaald call failed: {r}");
    assert_stamped_pdf(&via_content, &[("306", "396"), ("320", "430")]);
}
