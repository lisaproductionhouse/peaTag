//! Nguồn tài nguyên nhúng sẵn trong file thực thi: bộ icon SVG (không cần thư mục assets).

use std::borrow::Cow;

use anyhow::Result;
use gpui::{AssetSource, SharedString};

use crate::ui::icons::Icon;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let icon = path
            .strip_prefix("icons/")
            .and_then(|rest| rest.strip_suffix(".svg"))
            .and_then(Icon::from_name);
        Ok(icon.map(|icon| Cow::Owned(icon.svg().into_bytes())))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(Icon::ALL
            .iter()
            .map(|icon| icon.asset_path())
            .filter(|asset| asset.starts_with(path))
            .map(SharedString::from)
            .collect())
    }
}
