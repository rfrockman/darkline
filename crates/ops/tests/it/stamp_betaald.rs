//! Integration tests for the BETAALD invoice content-stream stamp in reader-ops.

use crate::common::Tmp;
use reader_ops::Bytes;
use reader_ops::edit::{self, EditDoc, Op, OpResult, SaveOptions};
use reader_ops::pdf::{Obj, Ref};
use std::sync::Arc;

/// Build a minimal valid PDF with one page per entry in `mediaboxes` (`[x0, y0, x1, y1]`).
fn build_pdf(mediaboxes: &[[f64; 4]]) -> Vec<u8> {
    // Object 1: Catalog, Object 2: Pages, Object 3: Helvetica Font,
    // then per page: (4 + 2*i) = Page, (5 + 2*i) = Contents stream.
    let mut objs: Vec<String> = Vec::new();
    objs.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    let kids: Vec<String> = (0..mediaboxes.len()).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), mediaboxes.len()));
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into());
    for (i, mb) in mediaboxes.iter().enumerate() {
        let content_num = 5 + 2 * i;
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [{} {} {} {}] /Contents {} 0 R /Resources << /Font << /F1 3 0 R >> >> >>",
            mb[0], mb[1], mb[2], mb[3], content_num
        ));
        let body = format!("BT /F1 12 Tf 72 700 Td (Invoice page {}) Tj ET\n", i + 1);
        objs.push(format!("<< /Length {} >>\nstream\n{}endstream", body.len(), body));
    }
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f\r\n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n\r\n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

fn page_content(doc: &EditDoc, pid: Ref) -> String {
    let pd = doc.get_dict(pid).expect("page dict");
    let parts: Vec<Obj> = match pd.get(b"Contents").map(|c| doc.resolve(c)) {
        Some(Obj::Array(a)) => a,
        Some(s @ Obj::Stream(_)) => vec![s],
        _ => vec![],
    };
    let mut raw = Vec::new();
    for part in parts {
        if let Obj::Stream(s) = doc.resolve(&part) {
            raw.extend(doc.stream_decoded(&s).expect("decode content stream"));
            raw.push(b'\n');
        }
    }
    String::from_utf8(raw).expect("content stream is UTF-8")
}

fn assert_betaald_stamped(doc: &EditDoc, page_idx: usize, expected_cx: &str, expected_cy: &str) {
    let pid = doc.page(page_idx).expect("page exists");
    let pd = doc.get_dict(pid).expect("page dict");

    // No annotations should exist on the page.
    if let Some(annots) = pd.get(b"Annots").map(|o| doc.resolve(o)) {
        assert!(annots.as_array().is_some_and(|a| a.is_empty()), "page {} unexpectedly has annotations: {:?}", page_idx + 1, annots);
    }

    let content = page_content(doc, pid);

    // Graphics state isolation and 18-degree CCW rotation centered at MediaBox center.
    let expected_cm = format!("0.9511 0.309 -0.309 0.9511 {expected_cx} {expected_cy} cm");
    assert!(content.contains(&expected_cm), "page {} missing transform `{expected_cm}` in:\n{content}", page_idx + 1);
    assert!(content.contains("q\n") && content.contains("\nQ\n"), "page {} missing q/Q graphics state isolation", page_idx + 1);

    // Rounded rectangle border: stroke RGB(0.72, 0, 0), line width 3, 4 cubic Bezier corners, stroke only.
    assert!(content.contains("0.72 0 0 RG"), "page {} missing border stroke color", page_idx + 1);
    assert!(content.contains("3 w"), "page {} missing border line width 3", page_idx + 1);
    assert!(content.contains("-239.296 -44.72 m"), "page {} missing rounded rect start point", page_idx + 1);
    assert!(content.contains(" h S"), "page {} missing stroke-only closed path", page_idx + 1);
    let curve_ops = content.matches(" c ").count() + content.matches(" c\n").count();
    assert!(curve_ops >= 4, "page {} expected 4 cubic Bezier curves for rounded corners, got {curve_ops}", page_idx + 1);

    // Text: RGB(0.80, 0, 0), Helvetica-Bold at 96 pt, centered baseline (-229.296, -30.72), "BETAALD".
    assert!(content.contains("0.8 0 0 rg"), "page {} missing text fill color", page_idx + 1);
    assert!(content.contains("96 Tf"), "page {} missing 96 pt font size", page_idx + 1);
    assert!(content.contains("1 0 0 1 -229.296 -30.72 Tm"), "page {} missing expected text position", page_idx + 1);
    assert!(content.contains("(BETAALD) Tj"), "page {} missing BETAALD text operator", page_idx + 1);

    // Resources: Font = Helvetica-Bold and ExtGState with /ca 0.38 and /CA 0.55.
    let res = doc.dget(&pd, b"Resources").and_then(|o| o.as_dict().cloned()).expect("page resources");
    let fonts = doc.dget(&res, b"Font").and_then(|o| o.as_dict().cloned()).expect("page fonts");
    let has_helv_bold = fonts.iter().any(|(name, v)| {
        let d = doc.resolve(v);
        let ok = d.as_dict().and_then(|fd| fd.name(b"BaseFont")) == Some(b"Helvetica-Bold");
        ok && content.contains(&format!("/{} 96 Tf", String::from_utf8_lossy(name)))
    });
    assert!(has_helv_bold, "page {} missing Helvetica-Bold font resource referenced at 96 Tf", page_idx + 1);

    let gstates = doc.dget(&res, b"ExtGState").and_then(|o| o.as_dict().cloned()).expect("page ExtGState");
    let has_alpha_gs = gstates.iter().any(|(name, v)| {
        let d = doc.resolve(v);
        let Some(gd) = d.as_dict() else { return false };
        let ca = gd.get(b"ca").and_then(Obj::as_f64);
        let cap_ca = gd.get(b"CA").and_then(Obj::as_f64);
        let alpha_ok = ca.is_some_and(|v| (v - 0.38).abs() < 1e-3) && cap_ca.is_some_and(|v| (v - 0.55).abs() < 1e-3);
        alpha_ok && content.contains(&format!("/{} gs", String::from_utf8_lossy(name)))
    });
    assert!(has_alpha_gs, "page {} missing ExtGState (/ca 0.38, /CA 0.55) referenced by gs", page_idx + 1);
}

#[test]
fn stamp_betaald_single_page() {
    let dir = Tmp::new("betaald-single");
    let src_path = dir.path("in.pdf");
    std::fs::write(&src_path, build_pdf(&[[0.0, 0.0, 595.28, 841.89]])).unwrap();
    let mut doc = edit::open(Arc::new(Bytes::open(&src_path).unwrap()), None, Some(&src_path)).unwrap();
    let res = doc.apply(Op::StampBetaald).unwrap();
    assert!(matches!(res, OpResult::Count(1)));

    let out = dir.path("stamped.pdf");
    doc.save(&out, false, &SaveOptions::default()).unwrap();

    let saved_bytes = Arc::new(Bytes::open(&out).unwrap());
    let reopened = edit::open(saved_bytes, None, Some(&out)).unwrap();
    assert_eq!(reopened.page_count(), 1);
    assert_betaald_stamped(&reopened, 0, "297.64", "420.945");

    let core_doc = reader_core::Document::open(&out).unwrap();
    let text = core_doc.text_page(0).unwrap().text();
    assert!(text.contains("BETAALD"), "extracted text missing BETAALD: {text:?}");
    assert!(text.contains("Invoice page 1"), "extracted text lost original content: {text:?}");
}

#[test]
fn stamp_betaald_multi_page_and_nonzero_mediabox() {
    let dir = Tmp::new("betaald-multi");
    let src_path = dir.path("in-multi.pdf");
    std::fs::write(
        &src_path,
        build_pdf(&[
            [0.0, 0.0, 612.0, 792.0],
            [0.0, 0.0, 595.28, 841.89],
            [50.0, 100.0, 645.0, 942.0],
        ]),
    )
    .unwrap();
    let mut doc = edit::open(Arc::new(Bytes::open(&src_path).unwrap()), None, Some(&src_path)).unwrap();
    let res = doc.apply(Op::StampBetaald).unwrap();
    assert!(matches!(res, OpResult::Count(3)));

    let out = dir.path("stamped-multi.pdf");
    doc.save(&out, false, &SaveOptions::default()).unwrap();

    let saved_bytes = Arc::new(Bytes::open(&out).unwrap());
    let reopened = edit::open(saved_bytes, None, Some(&out)).unwrap();
    assert_eq!(reopened.page_count(), 3);
    assert_betaald_stamped(&reopened, 0, "306", "396");
    assert_betaald_stamped(&reopened, 1, "297.64", "420.945");
    assert_betaald_stamped(&reopened, 2, "347.5", "521");

    let core_doc = reader_core::Document::open(&out).unwrap();
    for p in 0..3 {
        let text = core_doc.text_page(p).unwrap().text();
        assert!(text.contains("BETAALD"), "page {} text missing BETAALD: {text:?}", p + 1);
        assert!(text.contains(&format!("Invoice page {}", p + 1)), "page {} lost original content: {text:?}", p + 1);
    }
}
