//! `sniff` finds `[Content_Types].xml` in the zip central directory, wherever the writer put it.

use std::io::{Cursor, Write};

use deckcraft_model::defaults;

fn valid() -> Vec<u8> {
    deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export")
}

/// The entries of a valid export, `[Content_Types].xml` moved behind a 16 KiB stored entry, the way
/// LibreOffice orders them (`[Content_Types].xml` far from the first local header).
fn content_types_not_first(bytes: &[u8]) -> Vec<u8> {
    let mut src = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut es = vec![];
    for i in 0..src.len() {
        let mut f = src.by_index(i).expect("entry");
        let mut d = vec![];
        std::io::Read::read_to_end(&mut f, &mut d).expect("read");
        es.push((f.name().to_string(), d));
    }
    let at = es.iter().position(|(n, _)| n == "[Content_Types].xml").expect("content types");
    let ct = es.remove(at);
    es.insert(0, ("docProps/padding.bin".into(), vec![0x5a; 16 * 1024]));
    es.push(ct);
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (n, d) in &es {
        z.start_file(n.as_str(), o).expect("start");
        z.write_all(d).expect("write");
    }
    z.finish().expect("finish").into_inner()
}

#[test]
fn content_types_first_is_recognised() {
    assert!(deckcraft_pptx::sniff(&valid()));
}

#[test]
fn content_types_not_first_is_recognised_and_imports() {
    let b = content_types_not_first(&valid());
    let first = zip::ZipArchive::new(Cursor::new(&b)).expect("zip").by_index(0).expect("entry").name().to_string();
    assert_eq!(first, "docProps/padding.bin");
    // The old check read only the first 4,096 bytes; the name must be beyond them for this to mean anything.
    assert!(!b[..4096].windows(19).any(|w| w == b"[Content_Types].xml"));
    assert!(deckcraft_pptx::sniff(&b));
    let p = deckcraft_pptx::import(&b).expect("import");
    assert!(!p.slides.is_empty());
}

#[test]
fn pk_junk_is_not_a_package() {
    assert!(!deckcraft_pptx::sniff(b"PKjunk"));
    assert!(!deckcraft_pptx::sniff(b"PK"));
    assert!(!deckcraft_pptx::sniff(b""));
}

#[test]
fn name_in_an_entry_body_is_not_a_package() {
    // A zip that merely mentions the name inside an entry's data has no such entry.
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    z.start_file("notes.txt", o).expect("start");
    z.write_all(b"see [Content_Types].xml").expect("write");
    let b = z.finish().expect("finish").into_inner();
    assert!(b.starts_with(b"PK"));
    assert!(!deckcraft_pptx::sniff(&b));
}

#[test]
fn truncated_package_is_not_a_package() {
    let b = valid();
    assert!(!deckcraft_pptx::sniff(&b[..b.len() / 2]));
}
