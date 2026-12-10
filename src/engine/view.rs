//! Dữ liệu hiển thị cho 2 khung đối chiếu — thuần dữ liệu, không phụ thuộc GPUI: gióng hàng 2
//! văn bản theo dòng (kèm tô từng từ bị đổi), tô cú pháp HTML, đánh dấu từng đoạn đã dịch /
//! chưa dịch và dựng các "khối trang" cho chế độ Xem trang.
//!
//! Thuật toán diff dòng + từ và cách nhận biết đoạn dịch chuyển từ `diff.rs` của bản egui (vốn
//! trộn lẫn mã vẽ `LayoutJob`). Ở đây chỉ trả về dữ liệu theo "vai trò màu" (`Tone`); việc đổi
//! sang màu thật theo theme và vẽ do giao diện GPUI đảm nhiệm.

use std::collections::HashSet;
use std::ops::Range;

use ego_tree::{NodeId, NodeRef};
use scraper::{Html, Node, Selector};
use similar::{ChangeTag, TextDiff};

use super::doc::{Change, ChangeCounts};
use super::tagger;
use super::translate::UnitStatus;

// ---------------------------------------------------------------------------
// Kiểu dữ liệu
// ---------------------------------------------------------------------------

/// Vai trò màu, độc lập với theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    // Tô cú pháp HTML.
    Punct,
    Tag,
    AttrName,
    AttrValue,
    // Trạng thái.
    Success,
    Warning,
    Danger,
    // Nền.
    AccentSoft,
    SuccessSoft,
    DangerSoft,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub fg: Option<Tone>,
    pub bg: Option<Tone>,
}

/// Một dòng của khung mã.
#[derive(Clone, Debug)]
pub struct CodeLine {
    /// Số dòng hiển thị; `None` ở dòng đệm (phía kia có dòng mà phía này không có).
    pub number: Option<usize>,
    /// Nội dung đã bỏ ký tự xuống dòng, đã đổi tab thành khoảng trắng.
    pub text: String,
    /// Các đoạn có kiểu riêng, khoảng byte trong `text`, không chồng lấn, theo thứ tự.
    pub spans: Vec<(Range<usize>, Style)>,
    /// Dấu hiệu thay đổi (+ ~ −); chỉ có ở chế độ Cập nhật.
    pub mark: Option<Change>,
    /// Dòng có ít nhất một đoạn chưa dịch.
    pub untranslated: bool,
}

/// Một khối nội dung của chế độ Xem trang.
#[derive(Clone, Debug)]
pub struct PageBlock {
    /// `h1`, `h2`, `h3`, `li`, `button`, `a`, `small`, `label` hoặc `p`.
    pub tag: &'static str,
    pub text: String,
    pub mark: Option<Change>,
    pub untranslated: bool,
}

/// Dữ liệu của MỘT khung (trái hoặc phải).
#[derive(Clone, Debug, Default)]
pub struct PaneData {
    pub lines: Vec<CodeLine>,
    pub blocks: Vec<PageBlock>,
    /// Nội dung thẻ `<title>`.
    pub title: Option<String>,
}

/// Dữ liệu của cả 2 khung, đã gióng hàng với nhau.
#[derive(Clone, Debug)]
pub struct PairData {
    pub left: PaneData,
    pub right: PaneData,
    /// Số dòng thêm / sửa / xoá (chỉ tính ở chế độ Cập nhật).
    pub counts: ChangeCounts,
    /// Độ rộng của dòng dài nhất, tính theo số ô ký tự (ký tự CJK chiếm 2 ô).
    pub widest: usize,
}

pub struct PairInput<'a> {
    pub update_mode: bool,
    /// Văn bản bên trái: bản gốc (Tạo mới) hoặc bản đã xuất trước đó (Cập nhật). `None` nếu
    /// chưa có bản đã xuất — khi đó chỉ dựng khung bên phải, không đánh dấu thay đổi.
    pub left: Option<&'a str>,
    /// HTML bên phải: bản xuất của ngôn ngữ đang xem.
    pub right: &'a str,
    /// Trạng thái từng đoạn dịch của `right` (rỗng với ngôn ngữ gốc).
    pub right_units: &'a [UnitStatus],
}

/// Số ký tự tối đa hiển thị trên 1 dòng; dòng dài hơn bị cắt và thêm dấu "…". Chặn trường hợp
/// HTML đã nén thành 1 dòng hàng trăm KB làm treo giao diện.
const MAX_LINE_CHARS: usize = 1500;
const TAB_AS_SPACES: &str = "    ";

// ---------------------------------------------------------------------------
// Gióng hàng 2 văn bản theo dòng
// ---------------------------------------------------------------------------

/// Một dòng đã gióng hàng ở một phía.
#[derive(Clone, Debug)]
pub struct AlignedLine {
    /// Chỉ số dòng (từ 0) trong văn bản của chính phía đó.
    pub index: usize,
    pub kind: Change,
    /// Các khoảng byte (trong dòng) có từ bị đổi; chỉ có khi bật `emphasize`.
    pub emphasis: Vec<Range<usize>>,
}

#[derive(Clone, Debug)]
pub struct AlignedRow {
    /// `None` = dòng đệm bên trái (bên phải có dòng thêm mới).
    pub left: Option<AlignedLine>,
    /// `None` = dòng đệm bên phải (bên trái có dòng bị xoá).
    pub right: Option<AlignedLine>,
}

struct RawChange {
    tag: ChangeTag,
    /// (đoạn bị đổi?, nội dung) — nối lại thành đúng nguyên dòng, gồm cả ký tự xuống dòng.
    pieces: Vec<(bool, String)>,
}

/// Tổng số dòng tối đa để còn bật tô từng từ — diff nội dòng đắt hơn diff dòng nhiều; tệp lớn
/// hơn mức này vẫn được gióng hàng và đánh dấu theo dòng, chỉ bỏ phần tô từng từ.
const MAX_LINES_FOR_WORD_DIFF: usize = 6000;

fn raw_changes(old: &str, new: &str, emphasize: bool) -> Vec<RawChange> {
    let diff = TextDiff::from_lines(old, new);
    let mut out = Vec::new();
    if emphasize && old.lines().count() + new.lines().count() <= MAX_LINES_FOR_WORD_DIFF {
        // Có tô từng từ: dùng diff nội dòng (đắt hơn nên chỉ bật ở chế độ Cập nhật).
        for change in diff.iter_all_inline_changes() {
            let pieces: Vec<(bool, String)> = change
                .iter_strings_lossy()
                .map(|(emphasized, text)| (emphasized, text.into_owned()))
                .collect();
            out.push(RawChange {
                tag: change.tag(),
                pieces,
            });
        }
    } else {
        // Chỉ cần biết dòng nào bị thêm / xoá / giữ nguyên; vị trí dòng do `align_lines` tự đếm.
        for change in diff.iter_all_changes() {
            out.push(RawChange {
                tag: change.tag(),
                pieces: Vec::new(),
            });
        }
    }
    out
}

fn emphasis_ranges(pieces: &[(bool, String)], limit: usize) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut offset = 0usize;
    for (emphasized, text) in pieces {
        let end = offset + text.len();
        if *emphasized {
            let (start, stop) = (offset.min(limit), end.min(limit));
            if start < stop {
                ranges.push(start..stop);
            }
        }
        offset = end;
    }
    ranges
}

/// Gióng hàng `old` và `new` theo dòng. Mỗi dòng giống nhau thành 1 hàng; mỗi cụm khác nhau
/// được ghép theo vị trí (dòng thứ i bị xoá đứng cạnh dòng thứ i được thêm → "sửa"), phần dư
/// được đệm bằng dòng trống ở phía còn lại — nhờ đó 2 khung luôn có cùng số hàng và cuộn đồng
/// bộ khớp nhau. Cả 2 văn bản phải đã chuẩn hoá xuống dòng (`files::normalize_source`).
pub fn align_lines(old: &str, new: &str, emphasize: bool) -> Vec<AlignedRow> {
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    let mut rows: Vec<AlignedRow> = Vec::new();
    let mut deletes: Vec<AlignedLine> = Vec::new();
    let mut inserts: Vec<AlignedLine> = Vec::new();
    let mut old_index = 0usize;
    let mut new_index = 0usize;

    for change in raw_changes(old, new, emphasize) {
        match change.tag {
            ChangeTag::Equal => {
                flush_block(&mut rows, &mut deletes, &mut inserts);
                rows.push(AlignedRow {
                    left: Some(AlignedLine {
                        index: old_index,
                        kind: Change::Same,
                        emphasis: Vec::new(),
                    }),
                    right: Some(AlignedLine {
                        index: new_index,
                        kind: Change::Same,
                        emphasis: Vec::new(),
                    }),
                });
                old_index += 1;
                new_index += 1;
            }
            ChangeTag::Delete => {
                let limit = old_lines.get(old_index).map_or(0, |line| line.len());
                deletes.push(AlignedLine {
                    index: old_index,
                    kind: Change::Removed,
                    emphasis: emphasis_ranges(&change.pieces, limit),
                });
                old_index += 1;
            }
            ChangeTag::Insert => {
                let limit = new_lines.get(new_index).map_or(0, |line| line.len());
                inserts.push(AlignedLine {
                    index: new_index,
                    kind: Change::Added,
                    emphasis: emphasis_ranges(&change.pieces, limit),
                });
                new_index += 1;
            }
        }
    }
    flush_block(&mut rows, &mut deletes, &mut inserts);
    rows
}

fn flush_block(
    rows: &mut Vec<AlignedRow>,
    deletes: &mut Vec<AlignedLine>,
    inserts: &mut Vec<AlignedLine>,
) {
    let count = deletes.len().max(inserts.len());
    let mut delete_iter = deletes.drain(..);
    let mut insert_iter = inserts.drain(..);
    for _ in 0..count {
        let mut left = delete_iter.next();
        let mut right = insert_iter.next();
        if left.is_some() && right.is_some() {
            if let Some(line) = left.as_mut() {
                line.kind = Change::Modified;
            }
            if let Some(line) = right.as_mut() {
                line.kind = Change::Modified;
            }
        }
        rows.push(AlignedRow { left, right });
    }
}

pub fn count_rows(rows: &[AlignedRow]) -> ChangeCounts {
    let mut counts = ChangeCounts::default();
    for row in rows {
        if let Some(line) = &row.right {
            match line.kind {
                Change::Added => counts.added += 1,
                Change::Modified => counts.modified += 1,
                _ => {}
            }
        }
        if let Some(line) = &row.left {
            if line.kind == Change::Removed {
                counts.removed += 1;
            }
        }
    }
    counts
}

/// Đếm dòng thêm / sửa / xoá giữa 2 văn bản (không cần tô từng từ nên dùng diff dòng nhanh).
pub fn count_changes(old: &str, new: &str) -> ChangeCounts {
    count_rows(&align_lines(old, new, false))
}

/// Đếm phần tử thêm / xoá giữa bản đã xuất và bản mới theo tập `data-builder-id` — dùng khi
/// bản đã xuất không phải tiếng Anh nên không thể so nội dung với bản gốc tiếng Anh.
pub fn count_id_changes(old_html: &str, new_html: &str) -> ChangeCounts {
    let old: HashSet<String> = tagger::builder_ids(old_html).into_iter().collect();
    let new: HashSet<String> = tagger::builder_ids(new_html).into_iter().collect();
    ChangeCounts {
        added: new.difference(&old).count(),
        modified: 0,
        removed: old.difference(&new).count(),
    }
}

// ---------------------------------------------------------------------------
// Tô cú pháp HTML
// ---------------------------------------------------------------------------

fn is_name_end(byte: u8) -> bool {
    byte.is_ascii_whitespace() || byte == b'/' || byte == b'>'
}

fn is_attr_name_end(byte: u8) -> bool {
    byte.is_ascii_whitespace() || byte == b'=' || byte == b'>' || byte == b'/'
}

/// Bộ tách từ đơn giản cho HTML: trả về các khoảng byte kèm vai trò màu (dấu câu, tên thẻ, tên
/// thuộc tính, giá trị). Quét trên TOÀN văn bản nên xử lý được thẻ / chú thích nằm trên nhiều
/// dòng. Mọi ranh giới đều rơi vào ký tự ASCII nên luôn nằm đúng ranh giới ký tự UTF-8.
fn syntax_spans(text: &str) -> Vec<(Range<usize>, Tone)> {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut spans: Vec<(Range<usize>, Tone)> = Vec::new();
    let mut i = 0usize;

    while i < len {
        // Văn bản thường: nhảy tới dấu '<' kế tiếp.
        if bytes[i] != b'<' {
            match bytes[i..].iter().position(|&byte| byte == b'<') {
                Some(offset) => i += offset,
                None => break,
            }
            continue;
        }

        let rest = &text[i..];

        // Chú thích.
        if rest.starts_with("<!--") {
            let end = rest[4..].find("-->").map_or(len, |found| i + 4 + found + 3);
            spans.push((i..end, Tone::Punct));
            i = end;
            continue;
        }
        // Doctype / chỉ thị xử lý.
        if rest.starts_with("<!") || rest.starts_with("<?") {
            let end = rest.find('>').map_or(len, |found| i + found + 1);
            spans.push((i..end, Tone::Punct));
            i = end;
            continue;
        }

        let closing = rest.starts_with("</");
        let name_at = if closing { i + 2 } else { i + 1 };
        // '<' không mở thẻ (ví dụ "a < b") thì coi là văn bản thường.
        if !bytes
            .get(name_at)
            .is_some_and(|byte| byte.is_ascii_alphabetic())
        {
            i += 1;
            continue;
        }
        spans.push((i..name_at, Tone::Punct));
        let mut j = name_at;
        while j < len && !is_name_end(bytes[j]) {
            j += 1;
        }
        spans.push((name_at..j, Tone::Tag));
        let tag_name = text[name_at..j].to_ascii_lowercase();
        i = j;

        // Các thuộc tính cho tới dấu '>'.
        loop {
            while i < len && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= len {
                break;
            }
            if bytes[i] == b'>' {
                spans.push((i..i + 1, Tone::Punct));
                i += 1;
                break;
            }
            if bytes[i] == b'/' {
                if bytes.get(i + 1) == Some(&b'>') {
                    spans.push((i..i + 2, Tone::Punct));
                    i += 2;
                    break;
                }
                spans.push((i..i + 1, Tone::Punct));
                i += 1;
                continue;
            }

            // Tên thuộc tính.
            let name_start = i;
            while i < len && !is_attr_name_end(bytes[i]) {
                i += 1;
            }
            if i == name_start {
                // Ký tự lạ: bỏ qua để chắc chắn vòng lặp luôn tiến lên.
                i += 1;
                continue;
            }
            spans.push((name_start..i, Tone::AttrName));

            while i < len && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < len && bytes[i] == b'=' {
                spans.push((i..i + 1, Tone::Punct));
                i += 1;
                while i < len && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                if i < len && (bytes[i] == b'"' || bytes[i] == b'\'') {
                    let quote = bytes[i];
                    spans.push((i..i + 1, Tone::Punct));
                    i += 1;
                    let value_start = i;
                    while i < len && bytes[i] != quote {
                        i += 1;
                    }
                    if i > value_start {
                        spans.push((value_start..i, Tone::AttrValue));
                    }
                    if i < len {
                        spans.push((i..i + 1, Tone::Punct));
                        i += 1;
                    }
                } else {
                    let value_start = i;
                    while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                        i += 1;
                    }
                    if i > value_start {
                        spans.push((value_start..i, Tone::AttrValue));
                    }
                }
            }
        }

        // Nội dung <script> / <style> là mã chứ không phải HTML: bỏ qua tới thẻ đóng.
        if !closing && (tag_name == "script" || tag_name == "style") {
            let closer = format!("</{tag_name}");
            let lowered = text[i..].to_ascii_lowercase();
            i = lowered.find(&closer).map_or(len, |found| i + found);
        }
    }
    spans
}

/// Các thuộc tính do peaTag gắn vào — được nhấn nền để người dùng thấy ngay chỗ nào là phần bổ
/// sung. `data-editable` được tìm kèm dấu `="` nên không nhầm với `data-editable-attrs`.
const INJECTED_ATTRS: [&str; 4] = [
    "data-builder-id",
    "data-editable-attrs",
    "data-editable",
    "data-global-type",
];

/// Khoảng byte của MỌI lần xuất hiện `attr_name="..."` trong `html` (cả tên, dấu `=`, nháy và
/// giá trị). Duyệt bằng `str::get` nên không bao giờ panic khi gặp ký tự nhiều byte.
fn find_attr_spans(html: &str, attr_name: &str) -> Vec<Range<usize>> {
    let needle = format!("{attr_name}=\"");
    let mut spans = Vec::new();
    let mut search_from = 0usize;
    while let Some(rest) = html.get(search_from..) {
        let Some(found) = rest.find(&needle) else {
            break;
        };
        let start = search_from + found;
        let value_start = start + needle.len();
        let Some(value_rest) = html.get(value_start..) else {
            break;
        };
        let Some(quote) = value_rest.find('"') else {
            break;
        };
        let end = value_start + quote + 1;
        spans.push(start..end);
        search_from = end;
    }
    spans
}

fn injected_attr_spans(html: &str) -> Vec<Range<usize>> {
    let mut spans: Vec<Range<usize>> = Vec::new();
    for name in INJECTED_ATTRS {
        spans.extend(find_attr_spans(html, name));
    }
    spans.sort_by_key(|range| range.start);
    spans
}

// ---------------------------------------------------------------------------
// Các đoạn dịch (text node / thuộc tính) và khối trang
// ---------------------------------------------------------------------------

/// Thuộc tính có thể dịch — phải khớp `translate::apply`.
const TRANSLATABLE_ATTRS: [&str; 5] = ["placeholder", "alt", "title", "content", "value"];

struct Unit {
    text: String,
    is_attr: bool,
    node: NodeId,
}

/// Mọi đoạn có thể dịch trong `document`, theo thứ tự xuất hiện trong chuỗi HTML được
/// serialize: duyệt cây theo thứ tự trước; thuộc tính của một thẻ nằm ở thẻ mở nên đứng trước
/// các con của nó và theo đúng thứ tự khai báo (nhờ feature `deterministic` của scraper).
fn collect_units(document: &Html) -> Vec<Unit> {
    let mut units = Vec::new();
    for node in document.tree.root().descendants() {
        match node.value() {
            Node::Element(element) => {
                if element.attr("data-editable").is_none() {
                    continue;
                }
                for (name, value) in element.attrs.iter() {
                    let local: &str = &name.local;
                    let value: &str = value;
                    if TRANSLATABLE_ATTRS.contains(&local) && !value.trim().is_empty() {
                        units.push(Unit {
                            text: value.to_string(),
                            is_attr: true,
                            node: node.id(),
                        });
                    }
                }
            }
            Node::Text(text) => {
                let parent_is_tagged = node.parent().is_some_and(|parent| match parent.value() {
                    Node::Element(element) => element.attr("data-editable").is_some(),
                    _ => false,
                });
                let content: &str = &text.text;
                if parent_is_tagged && !content.trim().is_empty() {
                    units.push(Unit {
                        text: content.to_string(),
                        is_attr: false,
                        node: node.id(),
                    });
                }
            }
            _ => {}
        }
    }
    units
}

/// Chuỗi như html5ever sẽ serialize ra: `&`, nbsp luôn được thoát; trong thuộc tính thoát thêm
/// `"`, trong văn bản thoát thêm `<` và `>`.
fn escape_for_search(text: &str, in_attribute: bool) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '\u{a0}' => out.push_str("&nbsp;"),
            '"' if in_attribute => out.push_str("&quot;"),
            '<' if !in_attribute => out.push_str("&lt;"),
            '>' if !in_attribute => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
    out
}

/// Tìm vị trí từng đoạn trong chuỗi HTML bằng con trỏ chỉ tiến (các đoạn đã theo đúng thứ tự
/// xuất hiện). Đoạn nào không tìm thấy thì bỏ qua — chỉ mất phần tô màu, không ảnh hưởng nội
/// dung. Chỉ tô phần đã bỏ khoảng trắng hai đầu để nền không tràn sang dòng thụt lề.
fn locate_units(
    html: &str,
    units: &[Unit],
    statuses: &[UnitStatus],
) -> Vec<(Range<usize>, UnitStatus)> {
    let mut spans = Vec::new();
    let mut cursor = 0usize;
    for (unit, status) in units.iter().zip(statuses.iter()) {
        let needle = escape_for_search(&unit.text, unit.is_attr);
        if needle.trim().is_empty() {
            continue;
        }
        let Some(found) = html
            .get(cursor..)
            .and_then(|rest| rest.find(needle.as_str()))
        else {
            continue;
        };
        let start = cursor + found;
        let end = start + needle.len();
        cursor = end;
        let lead = needle.len() - needle.trim_start().len();
        let trail = needle.len() - needle.trim_end().len();
        if start + lead < end - trail {
            spans.push(((start + lead)..(end - trail), *status));
        }
    }
    spans
}

/// Thẻ không có nội dung hiển thị — bỏ qua khi dựng khối trang.
const SKIP_TAGS: &[&str] = &[
    "head", "script", "style", "noscript", "template", "svg", "iframe", "canvas",
];
/// Thẻ được coi là MỘT khối chữ (gộp toàn bộ chữ bên trong, kể cả thẻ inline lồng trong).
const TEXT_BLOCKS: &[&str] = &[
    "h1", "h2", "h3", "h4", "h5", "h6", "p", "li", "button", "label", "small", "td", "th", "dt",
    "dd", "figcaption", "blockquote",
];
/// Thẻ chứa các khối khác.
const CONTAINERS: &[&str] = &[
    "div", "section", "article", "header", "footer", "nav", "main", "aside", "form", "ul", "ol",
    "table", "tr", "tbody", "figure",
];

fn display_tag(name: &str) -> &'static str {
    match name {
        "h1" => "h1",
        "h2" => "h2",
        "h3" | "h4" | "h5" | "h6" => "h3",
        "li" => "li",
        "button" => "button",
        "a" => "a",
        "small" => "small",
        "label" => "label",
        _ => "p",
    }
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn inside_skipped(node: NodeRef<Node>) -> bool {
    node.parent().is_some_and(|parent| match parent.value() {
        Node::Element(element) => SKIP_TAGS.contains(&element.name()),
        _ => false,
    })
}

/// Toàn bộ chữ trong `node` (gộp khoảng trắng).
fn subtree_text(node: NodeRef<Node>) -> String {
    let mut text = String::new();
    for descendant in node.descendants() {
        if let Node::Text(content) = descendant.value() {
            if !inside_skipped(descendant) {
                text.push_str(&content.text);
                text.push(' ');
            }
        }
    }
    collapse_whitespace(&text)
}

/// Chỉ chữ là con TRỰC TIẾP của `node`.
fn direct_text(node: NodeRef<Node>) -> String {
    let mut text = String::new();
    for child in node.children() {
        if let Node::Text(content) = child.value() {
            text.push_str(&content.text);
            text.push(' ');
        }
    }
    collapse_whitespace(&text)
}

fn has_block_descendant(node: NodeRef<Node>) -> bool {
    node.descendants().skip(1).any(|descendant| {
        matches!(
            descendant.value(),
            Node::Element(element)
                if TEXT_BLOCKS.contains(&element.name()) || CONTAINERS.contains(&element.name())
        )
    })
}

fn push_block(out: &mut Vec<PageBlock>, tag: &'static str, text: String, untranslated: bool) {
    if !text.is_empty() {
        out.push(PageBlock {
            tag,
            text,
            mark: None,
            untranslated,
        });
    }
}

fn walk_blocks(node: NodeRef<Node>, missing: &HashSet<NodeId>, out: &mut Vec<PageBlock>) {
    for child in node.children() {
        let Node::Element(element) = child.value() else {
            continue;
        };
        let name = element.name();
        if SKIP_TAGS.contains(&name) {
            continue;
        }
        if TEXT_BLOCKS.contains(&name) && !has_block_descendant(child) {
            let untranslated = child
                .descendants()
                .any(|descendant| missing.contains(&descendant.id()));
            push_block(out, display_tag(name), subtree_text(child), untranslated);
        } else {
            // Thẻ chứa / thẻ inline đứng riêng: lấy phần chữ của chính nó, rồi đi tiếp vào con.
            let untranslated = child.children().any(|c| missing.contains(&c.id()));
            push_block(out, display_tag(name), direct_text(child), untranslated);
            walk_blocks(child, missing, out);
        }
    }
}

struct Analysis {
    unit_spans: Vec<(Range<usize>, UnitStatus)>,
    blocks: Vec<PageBlock>,
    title: Option<String>,
}

/// Phân tích 1 chuỗi HTML: vị trí các đoạn dịch (nếu có `statuses` khớp số lượng), các khối
/// của chế độ Xem trang và nội dung `<title>`.
fn analyze(html: &str, statuses: &[UnitStatus]) -> Analysis {
    let document = Html::parse_document(html);
    let units = collect_units(&document);

    let mut missing: HashSet<NodeId> = HashSet::new();
    let unit_spans = if statuses.len() == units.len() {
        for (unit, status) in units.iter().zip(statuses.iter()) {
            if !unit.is_attr && *status == UnitStatus::Missing {
                missing.insert(unit.node);
            }
        }
        locate_units(html, &units, statuses)
    } else {
        Vec::new()
    };

    let mut blocks = Vec::new();
    walk_blocks(document.tree.root(), &missing, &mut blocks);

    let title = Selector::parse("title")
        .ok()
        .and_then(|selector| {
            document
                .select(&selector)
                .next()
                .map(|element| element.text().collect::<String>().trim().to_string())
        })
        .filter(|title| !title.is_empty());

    Analysis {
        unit_spans,
        blocks,
        title,
    }
}

fn encode_blocks(blocks: &[PageBlock]) -> String {
    let mut out = String::new();
    for block in blocks {
        out.push_str(block.tag);
        out.push('\u{1f}');
        out.push_str(&block.text.replace('\n', " "));
        out.push('\n');
    }
    out
}

/// Đánh dấu thêm / sửa / xoá cho các khối trang bằng cùng bộ gióng hàng dòng (mỗi khối là một
/// dòng).
fn mark_blocks(left: &mut [PageBlock], right: &mut [PageBlock]) {
    let rows = align_lines(&encode_blocks(left), &encode_blocks(right), false);
    for row in &rows {
        if let Some(line) = &row.left {
            if line.kind != Change::Same {
                if let Some(block) = left.get_mut(line.index) {
                    block.mark = Some(line.kind);
                }
            }
        }
        if let Some(line) = &row.right {
            if line.kind != Change::Same {
                if let Some(block) = right.get_mut(line.index) {
                    block.mark = Some(line.kind);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Dựng từng dòng của khung mã
// ---------------------------------------------------------------------------

/// Vị trí [bắt đầu, kết thúc) theo byte của từng dòng (không gồm '\n'), khớp `str::lines`.
fn line_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0usize;
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            out.push((start, index));
            start = index + 1;
        }
    }
    if start < text.len() {
        out.push((start, text.len()));
    }
    out
}

/// Một phía đã được tính sẵn mọi lớp tô màu trên TOÀN văn bản.
struct Side<'a> {
    text: &'a str,
    lines: Vec<(usize, usize)>,
    syntax: Vec<(Range<usize>, Tone)>,
    injected: Vec<(Range<usize>, ())>,
    units: Vec<(Range<usize>, UnitStatus)>,
}

impl<'a> Side<'a> {
    fn new(text: &'a str, units: Vec<(Range<usize>, UnitStatus)>) -> Self {
        Side {
            text,
            lines: line_ranges(text),
            syntax: syntax_spans(text),
            injected: injected_attr_spans(text)
                .into_iter()
                .map(|range| (range, ()))
                .collect(),
            units,
        }
    }
}

/// Cắt một lớp (đã xếp theo vị trí, không chồng lấn) về đoạn [from, to) và đổi sang toạ độ
/// của dòng. `cursor` ghi nhớ nơi dừng lần trước vì các dòng được duyệt tăng dần.
fn clip<T: Copy>(
    layer: &[(Range<usize>, T)],
    from: usize,
    to: usize,
    cursor: &mut usize,
) -> Vec<(Range<usize>, T)> {
    while *cursor < layer.len() && layer[*cursor].0.end <= from {
        *cursor += 1;
    }
    let mut out = Vec::new();
    let mut k = *cursor;
    while k < layer.len() && layer[k].0.start < to {
        let start = layer[k].0.start.max(from);
        let end = layer[k].0.end.min(to);
        if start < end {
            out.push(((start - from)..(end - from), layer[k].1));
        }
        k += 1;
    }
    out
}

/// Gộp các lớp thành các đoạn không chồng lấn. Thứ tự ưu tiên (thấp → cao): cú pháp, nền thuộc
/// tính peaTag gắn, trạng thái dịch, nhấn từ bị đổi.
fn flatten(
    syntax: &[(Range<usize>, Tone)],
    injected: &[(Range<usize>, ())],
    units: &[(Range<usize>, UnitStatus)],
    emphasis: &[(Range<usize>, Style)],
) -> Vec<(Range<usize>, Style)> {
    let mut cuts: Vec<usize> = Vec::new();
    for (range, _) in syntax {
        cuts.push(range.start);
        cuts.push(range.end);
    }
    for (range, _) in injected {
        cuts.push(range.start);
        cuts.push(range.end);
    }
    for (range, _) in units {
        cuts.push(range.start);
        cuts.push(range.end);
    }
    for (range, _) in emphasis {
        cuts.push(range.start);
        cuts.push(range.end);
    }
    cuts.sort_unstable();
    cuts.dedup();

    let mut out: Vec<(Range<usize>, Style)> = Vec::new();
    for pair in cuts.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let covers = |range: &Range<usize>| range.start <= from && to <= range.end;

        let mut style = Style::default();
        if let Some((_, tone)) = syntax.iter().find(|(range, _)| covers(range)) {
            style.fg = Some(*tone);
        }
        if injected.iter().any(|(range, _)| covers(range)) {
            style.bg = Some(Tone::AccentSoft);
        }
        if let Some((_, status)) = units.iter().find(|(range, _)| covers(range)) {
            match status {
                UnitStatus::Dict | UnitStatus::Online => style.fg = Some(Tone::Success),
                UnitStatus::Missing => style.fg = Some(Tone::Warning),
                UnitStatus::Skip => {}
            }
        }
        if let Some((_, extra)) = emphasis.iter().find(|(range, _)| covers(range)) {
            if extra.fg.is_some() {
                style.fg = extra.fg;
            }
            if extra.bg.is_some() {
                style.bg = extra.bg;
            }
        }
        if style == Style::default() {
            continue;
        }

        let merge = out
            .last()
            .is_some_and(|(previous, previous_style)| previous.end == from && *previous_style == style);
        if merge {
            if let Some(last) = out.last_mut() {
                last.0.end = to;
            }
        } else {
            out.push((from..to, style));
        }
    }
    out
}

/// Đổi tab thành khoảng trắng, cắt dòng quá dài và đổi toạ độ các đoạn tô màu cho khớp.
fn finish_line(
    raw: &str,
    spans: Vec<(Range<usize>, Style)>,
) -> (String, Vec<(Range<usize>, Style)>) {
    let mut text = String::with_capacity(raw.len());
    // Vị trí mới (trong `text`) của từng vị trí byte cũ (trong `raw`).
    let mut map = vec![0usize; raw.len() + 1];
    let mut kept = 0usize;
    let mut truncated = false;

    for (index, ch) in raw.char_indices() {
        if kept >= MAX_LINE_CHARS {
            truncated = true;
            for slot in map.iter_mut().skip(index) {
                *slot = text.len();
            }
            break;
        }
        let here = text.len();
        for slot in map.iter_mut().skip(index).take(ch.len_utf8()) {
            *slot = here;
        }
        if ch == '\t' {
            text.push_str(TAB_AS_SPACES);
        } else {
            text.push(ch);
        }
        kept += 1;
    }
    if truncated {
        text.push('…');
    } else {
        let end = text.len();
        if let Some(slot) = map.last_mut() {
            *slot = end;
        }
    }

    let spans: Vec<(Range<usize>, Style)> = spans
        .into_iter()
        .filter_map(|(range, style)| {
            let start = *map.get(range.start)?;
            let end = *map.get(range.end)?;
            if start < end {
                Some((start..end, style))
            } else {
                None
            }
        })
        .collect();
    (text, spans)
}

/// Số ô ký tự của một dòng — ký tự CJK chiếm 2 ô.
fn cells(text: &str) -> usize {
    text.chars()
        .map(|ch| if (ch as u32) >= 0x2E80 { 2 } else { 1 })
        .sum()
}

fn emphasis_style(is_left: bool) -> Style {
    if is_left {
        Style {
            fg: Some(Tone::Danger),
            bg: Some(Tone::DangerSoft),
        }
    } else {
        Style {
            fg: Some(Tone::Success),
            bg: Some(Tone::SuccessSoft),
        }
    }
}

/// Dựng các dòng của một phía theo thứ tự hàng đã gióng. Trả về (các dòng, độ rộng dòng dài nhất).
fn build_lines(
    side: &Side,
    rows: &[AlignedRow],
    is_left: bool,
    with_marks: bool,
) -> (Vec<CodeLine>, usize) {
    let mut lines = Vec::with_capacity(rows.len());
    let mut widest = 0usize;
    let mut number = 0usize;
    let (mut syntax_at, mut injected_at, mut units_at) = (0usize, 0usize, 0usize);

    for row in rows {
        let aligned = if is_left {
            row.left.as_ref()
        } else {
            row.right.as_ref()
        };
        let Some(aligned) = aligned else {
            lines.push(CodeLine {
                number: None,
                text: String::new(),
                spans: Vec::new(),
                mark: None,
                untranslated: false,
            });
            continue;
        };

        number += 1;
        let (from, to) = side.lines.get(aligned.index).copied().unwrap_or((0, 0));
        let raw = side.text.get(from..to).unwrap_or("");

        let syntax = clip(&side.syntax, from, to, &mut syntax_at);
        let injected = clip(&side.injected, from, to, &mut injected_at);
        let units = clip(&side.units, from, to, &mut units_at);
        let untranslated = units
            .iter()
            .any(|(_, status)| *status == UnitStatus::Missing);
        let emphasis: Vec<(Range<usize>, Style)> =
            if with_marks && aligned.kind == Change::Modified {
                aligned
                    .emphasis
                    .iter()
                    .map(|range| (range.clone(), emphasis_style(is_left)))
                    .collect()
            } else {
                Vec::new()
            };

        let spans = flatten(&syntax, &injected, &units, &emphasis);
        let (text, spans) = finish_line(raw, spans);
        widest = widest.max(cells(&text));
        let mark = if with_marks && aligned.kind != Change::Same {
            Some(aligned.kind)
        } else {
            None
        };
        lines.push(CodeLine {
            number: Some(number),
            text,
            spans,
            mark,
            untranslated,
        });
    }
    (lines, widest)
}

/// Dựng dữ liệu cho cả 2 khung.
///
/// - Tạo mới: bên trái là bản gốc, bên phải là bản xuất; gióng hàng nhưng KHÔNG đánh dấu thay
///   đổi (hai bên khác nhau ở gần như mọi dòng vì có thẻ gắn thêm và bản dịch), chỉ tô đoạn
///   dịch / chưa dịch.
/// - Cập nhật: bên trái là bản đã xuất trước đó, bên phải là bản mới; đánh dấu dòng thêm / sửa
///   / xoá và tô từng từ bị đổi.
pub fn build_pair(input: &PairInput) -> PairData {
    let right_analysis = analyze(input.right, input.right_units);
    let right_side = Side::new(input.right, right_analysis.unit_spans);

    let Some(left_text) = input.left else {
        let rows: Vec<AlignedRow> = (0..right_side.lines.len())
            .map(|index| AlignedRow {
                left: None,
                right: Some(AlignedLine {
                    index,
                    kind: Change::Same,
                    emphasis: Vec::new(),
                }),
            })
            .collect();
        let (lines, widest) = build_lines(&right_side, &rows, false, false);
        return PairData {
            left: PaneData::default(),
            right: PaneData {
                lines,
                blocks: right_analysis.blocks,
                title: right_analysis.title,
            },
            counts: ChangeCounts::default(),
            widest,
        };
    };

    let left_analysis = analyze(left_text, &[]);
    let left_side = Side::new(left_text, Vec::new());
    let with_marks = input.update_mode;

    let rows = align_lines(left_text, input.right, with_marks);
    let counts = if with_marks {
        count_rows(&rows)
    } else {
        ChangeCounts::default()
    };
    let (left_lines, left_widest) = build_lines(&left_side, &rows, true, with_marks);
    let (right_lines, right_widest) = build_lines(&right_side, &rows, false, with_marks);

    let mut left_blocks = left_analysis.blocks;
    let mut right_blocks = right_analysis.blocks;
    if with_marks {
        mark_blocks(&mut left_blocks, &mut right_blocks);
    }

    PairData {
        left: PaneData {
            lines: left_lines,
            blocks: left_blocks,
            title: left_analysis.title,
        },
        right: PaneData {
            lines: right_lines,
            blocks: right_blocks,
            title: right_analysis.title,
        },
        counts,
        widest: left_widest.max(right_widest),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn align_pairs_replaced_lines_and_pads_the_rest() {
        let rows = align_lines("a\nb\nc\n", "a\nB\nc\nd\n", false);
        assert_eq!(rows.len(), 4);
        // Dòng giống nhau.
        assert_eq!(rows[0].left.as_ref().unwrap().kind, Change::Same);
        // Dòng sửa: b -> B, cả hai phía cùng "sửa".
        assert_eq!(rows[1].left.as_ref().unwrap().kind, Change::Modified);
        assert_eq!(rows[1].right.as_ref().unwrap().kind, Change::Modified);
        // Dòng thêm: phía trái là dòng đệm.
        assert!(rows[3].left.is_none());
        assert_eq!(rows[3].right.as_ref().unwrap().kind, Change::Added);
    }

    #[test]
    fn align_marks_pure_deletions_as_removed_with_padding_on_the_right() {
        let rows = align_lines("a\nx\nb\n", "a\nb\n", false);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1].left.as_ref().unwrap().kind, Change::Removed);
        assert!(rows[1].right.is_none());
    }

    #[test]
    fn count_changes_reports_added_modified_and_removed() {
        let counts = count_changes("a\nb\nc\ne\n", "a\nB\nc\nd\nf\n");
        // b->B sửa; e bị thay bằng d (sửa); f thêm.
        assert_eq!(counts.modified, 2);
        assert_eq!(counts.added, 1);
        assert_eq!(counts.removed, 0);
        assert_eq!(count_changes("same\n", "same\n").total(), 0);
    }

    #[test]
    fn emphasis_marks_only_the_changed_words() {
        let rows = align_lines("<p>Hello world</p>\n", "<p>Hello there</p>\n", true);
        let left = rows[0].left.as_ref().unwrap();
        let right = rows[0].right.as_ref().unwrap();
        assert_eq!(left.kind, Change::Modified);
        assert!(!left.emphasis.is_empty());
        assert!(!right.emphasis.is_empty());
        // Phần "<p>Hello " không bị nhấn.
        assert!(left.emphasis.iter().all(|range| range.start >= 9));
    }

    #[test]
    fn syntax_spans_classify_tag_attribute_and_value() {
        let spans = syntax_spans("<p class=\"a\">Hi</p>");
        assert!(spans.contains(&(0..1, Tone::Punct)));
        assert!(spans.contains(&(1..2, Tone::Tag)));
        assert!(spans.contains(&(3..8, Tone::AttrName)));
        assert!(spans.contains(&(10..11, Tone::AttrValue)));
        assert!(spans.contains(&(17..18, Tone::Tag)));
    }

    #[test]
    fn syntax_spans_skip_script_bodies_and_handle_comments() {
        let html = "<script>if (a < b) { x(); }</script><!-- <p> --><p>ok</p>";
        let spans = syntax_spans(html);
        // Nội dung script không sinh thẻ giả từ "a < b".
        let tags: Vec<&str> = spans
            .iter()
            .filter(|(_, tone)| *tone == Tone::Tag)
            .map(|(range, _)| &html[range.clone()])
            .collect();
        assert_eq!(tags, vec!["script", "script", "p", "p"]);
    }

    #[test]
    fn syntax_spans_never_split_multibyte_characters() {
        let html = "<p title=\"tiếng Việt\">中文 ệ</p>";
        for (range, _) in syntax_spans(html) {
            assert!(html.is_char_boundary(range.start));
            assert!(html.is_char_boundary(range.end));
        }
    }

    #[test]
    fn finish_line_expands_tabs_and_remaps_spans() {
        let style = Style {
            fg: Some(Tone::Tag),
            bg: None,
        };
        let (text, spans) = finish_line("\tab", vec![(1..3, style)]);
        assert_eq!(text, "    ab");
        assert_eq!(spans, vec![(4..6, style)]);
    }

    #[test]
    fn finish_line_truncates_very_long_lines() {
        let raw = "x".repeat(MAX_LINE_CHARS + 50);
        let (text, spans) = finish_line(&raw, Vec::new());
        assert!(text.ends_with('…'));
        assert_eq!(text.chars().count(), MAX_LINE_CHARS + 1);
        assert!(spans.is_empty());
    }

    #[test]
    fn analyze_builds_page_blocks_and_title() {
        let html = "<html><head><title>Trang chủ</title></head><body>\
                    <h1>Title</h1><p>Hello <b>world</b></p><ul><li>One</li><li>Two</li></ul>\
                    <script>var x = 1;</script></body></html>";
        let analysis = analyze(html, &[]);
        assert_eq!(analysis.title.as_deref(), Some("Trang chủ"));
        let blocks: Vec<(&str, &str)> = analysis
            .blocks
            .iter()
            .map(|block| (block.tag, block.text.as_str()))
            .collect();
        assert_eq!(
            blocks,
            vec![("h1", "Title"), ("p", "Hello world"), ("li", "One"), ("li", "Two")]
        );
    }

    #[test]
    fn analyze_locates_units_and_flags_missing_blocks() {
        let html = "<p data-builder-id=\"a_1\" data-editable=\"text\">Xin chao</p>";
        let analysis = analyze(html, &[UnitStatus::Missing]);
        assert_eq!(analysis.unit_spans.len(), 1);
        let (range, status) = analysis.unit_spans[0].clone();
        assert_eq!(&html[range], "Xin chao");
        assert_eq!(status, UnitStatus::Missing);
        assert!(analysis.blocks.iter().any(|block| block.untranslated));
    }

    #[test]
    fn analyze_ignores_statuses_when_the_count_does_not_match() {
        let html = "<p data-editable=\"text\">One</p>";
        let analysis = analyze(html, &[UnitStatus::Dict, UnitStatus::Dict]);
        assert!(analysis.unit_spans.is_empty());
    }

    #[test]
    fn find_attr_spans_does_not_confuse_prefix_attributes() {
        let html = "<p data-editable-attrs=\"x\" data-editable=\"text\">";
        let spans = find_attr_spans(html, "data-editable");
        assert_eq!(spans.len(), 1);
        assert_eq!(&html[spans[0].clone()], "data-editable=\"text\"");
    }

    #[test]
    fn build_pair_in_create_mode_has_equal_rows_and_no_marks() {
        let original = "<p>Hello</p>\n";
        let output = "<p data-builder-id=\"page_text_1\" data-editable=\"text\">Hello</p>\n";
        let pair = build_pair(&PairInput {
            update_mode: false,
            left: Some(original),
            right: output,
            right_units: &[UnitStatus::Skip],
        });
        assert_eq!(pair.left.lines.len(), pair.right.lines.len());
        assert!(pair.left.lines.iter().all(|line| line.mark.is_none()));
        assert!(pair.right.lines.iter().all(|line| line.mark.is_none()));
        assert_eq!(pair.counts, ChangeCounts::default());
    }

    #[test]
    fn build_pair_in_update_mode_marks_changes_and_counts_them() {
        let previous = "<p>Hello</p>\n<p>Bye</p>\n";
        let current = "<p>Hello</p>\n<p>Goodbye</p>\n<p>New</p>\n";
        let pair = build_pair(&PairInput {
            update_mode: true,
            left: Some(previous),
            right: current,
            right_units: &[],
        });
        assert_eq!(pair.counts.modified, 1);
        assert_eq!(pair.counts.added, 1);
        assert_eq!(pair.left.lines.len(), pair.right.lines.len());
        assert_eq!(pair.right.lines[1].mark, Some(Change::Modified));
        assert_eq!(pair.right.lines[2].mark, Some(Change::Added));
        // Dòng đệm bên trái của dòng thêm mới không có số dòng.
        assert_eq!(pair.left.lines[2].number, None);
    }

    #[test]
    fn build_pair_without_previous_export_only_builds_the_right_side() {
        let pair = build_pair(&PairInput {
            update_mode: true,
            left: None,
            right: "<p>Hi</p>\n",
            right_units: &[],
        });
        assert!(pair.left.lines.is_empty());
        assert_eq!(pair.right.lines.len(), 1);
        assert_eq!(pair.right.lines[0].mark, None);
    }

    #[test]
    fn untranslated_lines_are_flagged() {
        let html = "<p data-builder-id=\"a_1\" data-editable=\"text\">Hello</p>\n";
        let pair = build_pair(&PairInput {
            update_mode: false,
            left: Some("<p>Hello</p>\n"),
            right: html,
            right_units: &[UnitStatus::Missing],
        });
        assert!(pair.right.lines[0].untranslated);
        assert!(!pair.left.lines[0].untranslated);
    }

    #[test]
    fn count_id_changes_compares_builder_id_sets_ignoring_language_suffix() {
        let old = "<p data-builder-id=\"a_1_vi\"></p><p data-builder-id=\"a_2_vi\"></p>";
        let new = "<p data-builder-id=\"a_1\"></p><p data-builder-id=\"a_3\"></p>";
        let counts = count_id_changes(old, new);
        assert_eq!(counts.added, 1);
        assert_eq!(counts.removed, 1);
    }
}
