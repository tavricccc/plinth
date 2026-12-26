//! 轮廓字体的测试：通用字族名映射到系统字体，粗体、斜体和后备字体都能取到轮廓。

use super::*;

/// 回归：查过的字族名（包括找不到的）只增不减；字族名来自 SVG 文件，列出成千上万个名字时
/// 记下的名字和打开的字体数量会持续增长。
///
/// 超过上限时整体清空，之后仍能取到轮廓；断言逐轮检查两个缓存的大小都不超过上限。
#[test]
fn family_lookups_stay_bounded() {
    let fonts = OutlineFonts::new();
    for i in 0..MAX_FAMILIES * 3 {
        let _ = fonts.glyph(&[format!("dayleaf-no-such-family-{i}")], 400, false, 'a');
        let inner = fonts.inner.lock().unwrap();
        assert!(inner.lookup.len() <= MAX_FAMILIES);
        assert!(inner.faces.len() <= MAX_FAMILIES * 4);
    }
}
