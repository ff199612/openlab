//! Text import and save-as only. DOCX import never extracts files or follows relationships.
use std::{
    fs::File,
    io::{self, Cursor, Read, Write},
    path::Path,
};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

const MIB: usize = 1024 * 1024;
const TEXT_LIMIT: usize = 4 * MIB;
const XML_LIMIT: usize = 16 * MIB;
const ZIP_LIMIT: usize = 32 * MIB;
const MAIN: &str = "word/document.xml";
const WORD_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const STRICT_NS: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";

enum Format {
    Word,
    Text,
}

fn format(path: &Path) -> Result<Format, String> {
    let extension = path.extension().and_then(|s| s.to_str()).unwrap_or_default();
    match extension.to_ascii_lowercase().as_str() {
        "docx" => Ok(Format::Word),
        "doc" => Err("旧版 .doc 请先用 Word 或 WPS 另存为 .docx。".into()),
        "txt" | "md" | "markdown" | "mdx" | "rst" | "csv" | "tsv" | "log" | "json"
        | "jsonl" | "toml" | "yaml" | "yml" | "ini" | "cfg" | "conf" | "xml" | "html"
        | "htm" | "css" | "scss" | "less" | "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx"
        | "vue" | "svelte" | "py" | "pyw" | "rs" | "c" | "cc" | "cpp" | "cxx" | "h"
        | "hh" | "hpp" | "cs" | "go" | "java" | "kt" | "swift" | "php" | "rb" | "r"
        | "scala" | "sql" | "sh" | "bash" | "ps1" | "bat" | "cmd" | "lua" | "dart"
        | "tex" | "ipynb" => Ok(Format::Text),
        _ => Err("不支持该文件类型，请选择 DOCX、UTF-8 文本、Markdown 或源码文件。".into()),
    }
}

fn bounded(reader: impl Read, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader.take((limit + 1) as u64).read_to_end(&mut bytes)
        .map_err(|e| format!("读取文件失败：{e}"))?;
    if bytes.len() > limit {
        return Err(format!("文件内容超过 {} MiB，未截断导入。", limit / MIB));
    }
    Ok(bytes)
}

pub fn read(path: &Path) -> Result<String, String> {
    let kind = format(path)?;
    let file = File::open(path).map_err(|e| format!("无法打开文件：{e}"))?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("请选择普通文件。".into());
    }
    match kind {
        Format::Text => {
            let mut text = String::from_utf8(bounded(file, TEXT_LIMIT)?)
                .map_err(|_| "不是有效的 UTF-8 文本，请先转换编码。")?;
            if text.starts_with('\u{feff}') {
                text.remove(0);
            }
            check_text(&text)?;
            Ok(text)
        }
        Format::Word => {
            let mut package = ZipArchive::new(Cursor::new(bounded(file, ZIP_LIMIT)?))
                .map_err(|e| format!("无法读取 DOCX，请检查文件是否损坏或加密：{e}"))?;
            let part = package.by_name(MAIN).map_err(|e| format!("无法打开 Word 正文：{e}"))?;
            let expected = part.size();
            if expected > XML_LIMIT as u64 {
                return Err("Word 正文 XML 超过 16 MiB。".into());
            }
            let xml = bounded(part, XML_LIMIT)?;
            if xml.len() as u64 != expected {
                return Err("Word 正文数据不完整。".into());
            }
            extract(std::str::from_utf8(&xml).map_err(|_| "Word 正文不是 UTF-8 XML。")?)
        }
    }
}

fn check_text(text: &str) -> Result<(), String> {
    if text.len() > TEXT_LIMIT {
        return Err("正文超过 4 MiB，请分段处理。".into());
    }
    if text.contains('\0') {
        return Err("内容含空字符，可能是二进制文件或非 UTF-8 文本。".into());
    }
    Ok(())
}

fn extract(xml: &str) -> Result<String, String> {
    use roxmltree::{Document, ParsingOptions};
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: 1_000_000,
        ..Default::default()
    };
    let doc = Document::parse_with_options(xml, options)
        .map_err(|e| format!("Word 正文 XML 无效或过于复杂：{e}"))?;
    let root = doc.root_element();
    let ns = root.tag_name().namespace().unwrap_or_default();
    if !matches!(ns, WORD_NS | STRICT_NS) || !root.has_tag_name((ns, "document")) {
        return Err("不是有效的 Word 正文。".into());
    }
    let body = root.children().find(|n| n.has_tag_name((ns, "body")))
        .ok_or("Word 文件缺少正文。")?;
    let mut text = String::new();
    collect(body, ns, &mut text, 0)?;
    if text.ends_with('\n') {
        text.pop();
    }
    check_text(&text)?;
    Ok(text)
}

fn collect(node: roxmltree::Node<'_, '_>, ns: &str, text: &mut String, depth: usize) -> Result<(), String> {
    if depth > 128 {
        return Err("Word 正文嵌套过深。".into());
    }
    let tag = node.tag_name();
    let name = if tag.namespace() == Some(ns) { tag.name() } else { "" };
    let start = text.len();
    match name {
        "del" | "moveFrom" | "pPr" | "rPr" => return Ok(()),
        "t" => {
            for child in node.children().filter(|c| c.is_text()) {
                text.push_str(child.text().unwrap_or_default());
            }
        }
        "tab" => text.push('\t'),
        "br" | "cr" => text.push('\n'),
        _ => {
            for child in node.children().filter(|c| c.is_element()) {
                collect(child, ns, text, depth + 1)?;
            }
        }
    }
    match name {
        "p" => text.push('\n'),
        "tc" => {
            // Replace only the last paragraph separator, retaining blank cells.
            if text.len() > start && text.ends_with('\n') {
                text.pop();
            }
            text.push('\t');
        }
        "tr" => {
            if text.len() > start && text.ends_with('\t') {
                text.pop();
            }
            text.push('\n');
        }
        _ => {}
    }
    Ok(())
}

const TYPES: &str = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;
const RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

fn word_xml(text: &str) -> Result<String, String> {
    let mut xml = format!(r#"<w:document xmlns:w="{WORD_NS}"><w:body>"#);
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    // Stay within the importer's node budget even for input made mostly of tabs/newlines.
    let mut nodes = 6;
    for line in normalized.split('\n') {
        nodes += 2;
        xml.push_str("<w:p><w:r>");
        for (i, segment) in line.split('\t').enumerate() {
            if i > 0 {
                nodes += 1;
                xml.push_str("<w:tab/>");
            }
            if !segment.is_empty() {
                nodes += 2;
                xml.push_str(r#"<w:t xml:space="preserve">"#);
                for ch in segment.chars() {
                    match ch {
                        '&' => xml.push_str("&amp;"),
                        '<' => xml.push_str("&lt;"),
                        '>' => xml.push_str("&gt;"),
                        '\0'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => {
                            return Err("正文含 Word 不支持的控制字符。".into());
                        }
                        _ => xml.push(ch),
                    }
                }
                xml.push_str("</w:t>");
            }
            if nodes >= 1_000_000 {
                return Err("段落或制表符过多，请分段保存。".into());
            }
            if xml.len() > XML_LIMIT {
                return Err("生成的 Word 正文 XML 超过 16 MiB。".into());
            }
        }
        xml.push_str("</w:r></w:p>");
    }
    xml.push_str(r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"#);
    if xml.len() > XML_LIMIT {
        return Err("生成的 Word 正文 XML 超过 16 MiB。".into());
    }
    Ok(xml)
}

fn package(file: &mut File, xml: &str) -> zip::result::ZipResult<()> {
    let mut writer = ZipWriter::new(file);
    for (name, content) in [("[Content_Types].xml", TYPES), ("_rels/.rels", RELS), (MAIN, xml)] {
        writer.start_file(name, SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated))?;
        writer.write_all(content.as_bytes())?;
    }
    writer.finish()?;
    Ok(())
}

pub fn save(path: &Path, text: &str) -> Result<(), String> {
    let kind = format(path)?;
    check_text(text)?;
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(|e| format!("无法创建临时文件：{e}"))?;
    match kind {
        Format::Text => tmp.write_all(text.as_bytes()).map_err(|e| format!("写入失败：{e}"))?,
        Format::Word => {
            let xml = word_xml(text)?;
            package(tmp.as_file_mut(), &xml).map_err(|e| format!("创建 Word 文件失败：{e}"))?;
        }
    }
    tmp.as_file().sync_all().map_err(|e| format!("文件写入失败：{e}"))?;
    // Publish only after completing the whole file. Never check-then-overwrite.
    tmp.persist_noclobber(path).map_err(|e| match e.error.kind() {
        io::ErrorKind::AlreadyExists => "文件已存在，请使用新文件名，不会覆盖原文件。".to_owned(),
        _ => format!("无法另存文件：{}", e.error),
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn round_trip_and_refuse_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let text = "  甲 & <乙> 📝\t尾  \n\n第二段\n";
        for name in ["新文档.DOCX", "notes.md", "lib.rs", "文稿.txt"] {
            let path = dir.path().join(name);
            save(&path, text).unwrap();
            assert_eq!(read(&path).unwrap(), text);
            let original = fs::read(&path).unwrap();
            assert!(save(&path, "覆盖").is_err());
            assert_eq!(fs::read(&path).unwrap(), original);
        }
    }

    #[test]
    fn word_body_table_and_revisions() {
        let xml = format!(r#"<x:document xmlns:x="{STRICT_NS}"><x:body>
          <x:p><x:pPr><x:tabs><x:tab/></x:tabs></x:pPr><x:r><x:t>原</x:t><x:br/><x:t>文</x:t></x:r></x:p>
          <x:tbl><x:tr><x:tc><x:p><x:r><x:t>A</x:t></x:r></x:p></x:tc><x:tc><x:p/></x:tc></x:tr>
          <x:tr><x:tc><x:p/></x:tc><x:tc><x:p><x:r><x:t>B</x:t></x:r></x:p></x:tc></x:tr></x:tbl>
          <x:p><x:del><x:r><x:delText>旧</x:delText></x:r></x:del><x:ins><x:r><x:t>新</x:t></x:r></x:ins></x:p>
          </x:body></x:document>"#);
        assert_eq!(extract(&xml).unwrap(), "原\n文\nA\t\n\tB\n新");
    }

    #[test]
    fn reject_invalid_or_oversize_without_partial_output() {
        let dir = tempfile::tempdir().unwrap();
        let word = dir.path().join("bad.docx");
        assert!(save(&word, "a\u{b}b").is_err());
        assert!(!word.exists());
        fs::write(&word, b"not a zip").unwrap();
        assert!(read(&word).is_err());
        assert!(extract("<malformed>").is_err());
        assert!(save(&dir.path().join("old.doc"), "test").is_err());
        let path = dir.path().join("test.py");
        let large = "a".repeat(TEXT_LIMIT + 1);
        assert!(save(&path, &large).is_err());
        assert!(!path.exists());
        fs::write(&path, large).unwrap();
        assert!(read(&path).is_err());
        fs::write(&path, [0xff, 0xfe]).unwrap();
        assert!(read(&path).is_err());
        fs::write(&path, "\u{feff}中文\r\n").unwrap();
        assert_eq!(read(&path).unwrap(), "中文\r\n");
    }
}
