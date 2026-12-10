//! "Đơn vị dịch" của một tài liệu đã gắn thẻ, và phân loại thay đổi so với bản đã xuất.
//!
//! Định nghĩa đơn vị khớp đúng bộ duyệt của bản egui (`translate/apply.rs`): với MỖI thẻ có
//! `data-editable`, mỗi thuộc tính placeholder/alt/title/content/value không rỗng là một đơn vị,
//! và mỗi đoạn text là CON TRỰC TIẾP của thẻ đó cũng là một đơn vị (text nằm trong thẻ con chưa
//! được gắn thẻ riêng không tính). Nhờ vậy số đoạn hiển thị trên giao diện chính là số đoạn thật
//! sự được dịch ở bước sau.

use std::collections::HashMap;
use std::sync::LazyLock;

use scraper::{Html, Node, Selector};

use super::tagger::base_builder_id;

const TRANSLATABLE_ATTRS: [&str; 5] = ["placeholder", "alt", "title", "content", "value"];

static TAGGED: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("[data-editable]").expect("selector tĩnh hợp lệ"));

/// Một đoạn văn bản (hoặc giá trị thuộc tính) cần dịch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    /// Tên thẻ HTML chứa đoạn (`p`, `h1`, `meta`...).
    pub tag: String,
    /// `data-builder-id` đã bóc hậu tố ngôn ngữ (`page_text_1_en` -> `page_text_1`).
    pub id: String,
    /// `None` nếu là text con trực tiếp; `Some("title")`... nếu là giá trị thuộc tính.
    pub attr: Option<&'static str>,
    /// Nguyên văn, giữ cả khoảng trắng đầu/cuối (cần cho việc dịch và ghi lại đúng chỗ).
    pub text: String,
}

/// Thu gọn mọi chuỗi khoảng trắng (kể cả xuống dòng, thụt lề) thành một dấu cách, bỏ khoảng trắng hai đầu.
pub fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Mọi đơn vị dịch của `html`, theo thứ tự tài liệu (mỗi thẻ: thuộc tính trước, text sau).
pub fn collect_units(html: &str) -> Vec<Unit> {
    let document = Html::parse_document(html);
    let mut units = Vec::new();

    for el in document.select(&TAGGED) {
        let elem = el.value();
        let id = base_builder_id(elem.attr("data-builder-id").unwrap_or("")).to_string();
        let tag = elem.name().to_string();

        for attr in TRANSLATABLE_ATTRS {
            if let Some(value) = elem.attr(attr) {
                if !value.trim().is_empty() {
                    units.push(Unit {
                        tag: tag.clone(),
                        id: id.clone(),
                        attr: Some(attr),
                        text: value.to_string(),
                    });
                }
            }
        }

        // Chỉ con TRỰC TIẾP của thẻ — đúng như `apply_translation` của bản cũ.
        for child in el.children() {
            if let Node::Text(text) = child.value() {
                if !text.text.trim().is_empty() {
                    units.push(Unit {
                        tag: tag.clone(),
                        id: id.clone(),
                        attr: None,
                        text: text.text.to_string(),
                    });
                }
            }
        }
    }

    units
}

/// Thay đổi của một đoạn so với bản đã xuất (chế độ Cập nhật).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitChange {
    Same,
    Added,
    /// Đoạn đã có ở bản đã xuất nhưng nội dung khác; `prev` là nội dung cũ.
    Modified { prev: String },
    /// Đoạn chỉ còn ở bản đã xuất (bản mới không còn).
    Removed,
}

/// Một đoạn kèm thay đổi của nó.
#[derive(Debug, Clone)]
pub struct Analyzed {
    pub unit: Unit,
    pub change: UnitChange,
}

/// Không có bản đã xuất để so: mọi đoạn coi như không đổi.
pub fn mark_all_same(units: Vec<Unit>) -> Vec<Analyzed> {
    units
        .into_iter()
        .map(|unit| Analyzed { unit, change: UnitChange::Same })
        .collect()
}

type Slot = (String, Option<&'static str>);

/// So các đoạn của bản mới với bản đã xuất.
///
/// Hai đoạn là "cùng một đoạn" khi trùng `data-builder-id` (đã kế thừa ID ở bước gắn thẻ), trùng
/// thuộc tính, và cùng thứ tự trong thẻ. Cùng đoạn + cùng nội dung -> `Same`, khác nội dung ->
/// `Modified`; đoạn mới không có ở bản cũ -> `Added`; đoạn cũ không còn ở bản mới -> `Removed`,
/// được chèn ngay sau đoạn cũ còn tồn tại liền trước nó để giữ đúng vị trí.
pub fn classify(new_units: Vec<Unit>, old_units: Vec<Unit>) -> Vec<Analyzed> {
    let mut old_groups: HashMap<Slot, Vec<usize>> = HashMap::new();
    for (index, unit) in old_units.iter().enumerate() {
        old_groups.entry((unit.id.clone(), unit.attr)).or_default().push(index);
    }

    let mut seen: HashMap<Slot, usize> = HashMap::new();
    let mut old_to_new: Vec<Option<usize>> = vec![None; old_units.len()];
    let mut analyzed: Vec<Analyzed> = Vec::with_capacity(new_units.len());

    for (new_index, unit) in new_units.into_iter().enumerate() {
        let slot: Slot = (unit.id.clone(), unit.attr);
        let ordinal = {
            let counter = seen.entry(slot.clone()).or_insert(0);
            let current = *counter;
            *counter += 1;
            current
        };
        let matched = old_groups.get(&slot).and_then(|group| group.get(ordinal)).copied();

        let change = match matched {
            Some(old_index) => {
                old_to_new[old_index] = Some(new_index);
                let old_text = &old_units[old_index].text;
                if collapse_ws(old_text) == collapse_ws(&unit.text) {
                    UnitChange::Same
                } else {
                    UnitChange::Modified { prev: old_text.clone() }
                }
            }
            None => UnitChange::Added,
        };
        analyzed.push(Analyzed { unit, change });
    }

    // Đoạn cũ không còn: gắn vào khe ngay sau đoạn cũ còn tồn tại liền trước (khe 0 = đầu danh sách).
    let mut inserts: Vec<Vec<Analyzed>> = (0..=analyzed.len()).map(|_| Vec::new()).collect();
    let mut anchor: Option<usize> = None;
    for (old_index, old_unit) in old_units.into_iter().enumerate() {
        match old_to_new[old_index] {
            Some(new_index) => anchor = Some(new_index),
            None => {
                let slot_index = anchor.map_or(0, |new_index| new_index + 1);
                inserts[slot_index].push(Analyzed { unit: old_unit, change: UnitChange::Removed });
            }
        }
    }

    let mut result: Vec<Analyzed> = Vec::new();
    let mut slots = inserts.into_iter();
    result.extend(slots.next().unwrap_or_default());
    for item in analyzed {
        result.push(item);
        result.extend(slots.next().unwrap_or_default());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(id: &str, text: &str) -> Unit {
        Unit { tag: "p".to_string(), id: id.to_string(), attr: None, text: text.to_string() }
    }

    #[test]
    fn collects_direct_text_and_attributes_in_document_order() {
        let html = r#"<html><body>
            <p data-builder-id="page_text_1" data-editable="text">Xin <b>chao</b> ban</p>
            <input data-builder-id="page_input_1" data-editable="input" placeholder="Your email">
            <p>Khong duoc tag</p>
        </body></html>"#;

        let got: Vec<(String, Option<&str>, String)> = collect_units(html)
            .into_iter()
            .map(|u| (u.id, u.attr, u.text))
            .collect();

        assert_eq!(
            got,
            vec![
                ("page_text_1".to_string(), None, "Xin ".to_string()),
                ("page_text_1".to_string(), None, " ban".to_string()),
                ("page_input_1".to_string(), Some("placeholder"), "Your email".to_string()),
            ]
        );
    }

    #[test]
    fn collected_ids_have_the_language_suffix_stripped() {
        let html = r#"<html><body><p data-builder-id="page_text_1_vi" data-editable="text">Xin chao</p></body></html>"#;
        let units = collect_units(html);
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].id, "page_text_1");
    }

    #[test]
    fn collapse_ws_flattens_newlines_and_indentation() {
        assert_eq!(collapse_ws("  Hello \n     world  "), "Hello world");
    }

    #[test]
    fn classify_marks_same_modified_added_and_removed_in_place() {
        let old = vec![unit("a", "One."), unit("b", "Two."), unit("c", "Three.")];
        let new = vec![unit("a", "One."), unit("c", "Three changed."), unit("d", "Four.")];

        let result = classify(new, old);
        let summary: Vec<(String, UnitChange)> =
            result.into_iter().map(|a| (a.unit.id, a.change)).collect();

        assert_eq!(
            summary,
            vec![
                ("a".to_string(), UnitChange::Same),
                // "b" bị xoá nằm ngay sau "a" (đoạn cũ còn tồn tại liền trước nó).
                ("b".to_string(), UnitChange::Removed),
                ("c".to_string(), UnitChange::Modified { prev: "Three.".to_string() }),
                ("d".to_string(), UnitChange::Added),
            ]
        );
    }

    #[test]
    fn classify_ignores_whitespace_only_differences() {
        let old = vec![unit("a", "Hello   world")];
        let new = vec![unit("a", "Hello\n    world")];
        let result = classify(new, old);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].change, UnitChange::Same);
    }

    #[test]
    fn classify_pairs_several_text_nodes_of_one_element_by_order() {
        let old = vec![unit("a", "Xin "), unit("a", " ban")];
        let new = vec![unit("a", "Xin "), unit("a", " ban oi")];
        let result = classify(new, old);
        assert_eq!(result[0].change, UnitChange::Same);
        assert_eq!(result[1].change, UnitChange::Modified { prev: " ban".to_string() });
    }

    #[test]
    fn classify_puts_removed_units_at_the_front_when_nothing_precedes_them() {
        let old = vec![unit("gone", "Old intro."), unit("a", "Keep.")];
        let new = vec![unit("a", "Keep.")];
        let result = classify(new, old);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].change, UnitChange::Removed);
        assert_eq!(result[1].change, UnitChange::Same);
    }

    #[test]
    fn mark_all_same_keeps_every_unit() {
        let result = mark_all_same(vec![unit("a", "One."), unit("b", "Two.")]);
        assert_eq!(result.len(), 2);
        assert!(result.iter().all(|a| a.change == UnitChange::Same));
    }
}
