//! 单个字体文件的加载、选择和可变字体字重调整。
//!
//! 负责按需读取字体文件（[`load`]），在字体集合中按 PostScript 名或集合下标选取
//! 字体或命名实例（[`select`]），以及按字重偏移打开单个 [`Face`]。

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::SystemTime;

use skrifa::Font;
use skrifa::Tag;
use skrifa::font::InstanceBuilder;
use skrifa::font::attribute::Style;
use skrifa::raw::FileRef;
use skrifa::raw::types::{F2Dot14, GlyphId, NameId};

use crate::text::font_path::FontFile;

/// 一个已经打开的字体文件实例。
pub(crate) struct Face {
    /// 已应用可变坐标的 `skrifa::Font`，同文件的多个字面共享底层字节。
    font: Font,
    /// 字体文件的共享原始字节（按需供测试或诊断使用）。
    #[cfg_attr(not(test), allow(dead_code))]
    data: Arc<FontData>,
    /// 所选字体在集合中的下标。
    #[cfg_attr(not(test), allow(dead_code))]
    index: u32,
    /// 可变字体的归一化坐标：请求的是命名实例（如 `PingFangSC-Regular`）时取该实例的坐标，
    /// 否则把 `wght` 轴固定为 400 字重，再加上打开时给定的偏移；不是可变字体，或以不固定字重的
    /// 方式打开时为空。
    ///
    /// 系统等宽字体 `SFNSMono.ttf` 的 `wght` 轴默认值约为 295（取自该字体的 `fvar` 表），
    /// 低于常规字重 400，因此需要固定。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) coords: Vec<i16>,
    /// 笔画加宽的量与字号之比，补足字体自身达不到的字重。
    pub(crate) embolden: f32,
}

impl Face {
    /// 返回已配置好坐标的 `skrifa` 字体。
    pub(crate) fn font(&self) -> &Font {
        &self.font
    }

    /// 返回 `c` 在本字面中的字形编号；缺字时返回 0。
    pub(crate) fn glyph(&self, c: char) -> u16 {
        glyph(&self.font, c)
    }

    /// 返回每 em 的字体单位数（至少为 1）。
    pub(crate) fn units_per_em(&self) -> f32 {
        f32::from(self.font.units_per_em().max(1))
    }

    /// 返回字形 `glyph` 在逻辑像素字号 `size` 下的水平前进宽度。
    pub(crate) fn advance(&self, glyph: u16, size: f32) -> f32 {
        self.font
            .glyph_metrics()
            .h_advance(GlyphId::new(glyph.into()))
            * size
            / self.units_per_em()
    }

    /// 返回底层字体数据及集合下标（仅用于测试）。
    #[cfg(test)]
    pub(super) fn raw_data(&self) -> (&Arc<FontData>, u32) {
        (&self.data, self.index)
    }

    /// 打开 `file` 指定的字体（`.ttc` 集合中按 PostScript 名或下标选取），可变字体不是命名实例时
    /// 把字重固定为 400（见 [`Self::coords`]）。
    ///
    /// 文件无法打开、映射或解析，或字体中没有可绘制的字形数据时返回 `None`。
    pub(crate) fn open(file: &FontFile) -> Option<Face> {
        Self::open_at(file, 0)
    }

    /// 同 [`Self::open`]，字重在字体自身的基础上加 `shift`（正数更粗）。
    ///
    /// 依次采用：沿 `wght` 轴调整、改用同目录中同族的字体（见 `sibling`）、加宽笔画
    /// （[`Self::embolden`]）。笔画只能加宽，调细时达不到的部分不处理。
    pub(crate) fn open_at(file: &FontFile, shift: i16) -> Option<Face> {
        Self::open_as(file, Some(shift))
    }

    /// 同 [`Self::open`]；`pin_weight` 为假时不固定字重，可变字体不是命名实例时坐标为空，由
    /// 调用方按需要的字重另算（SVG 文字的轮廓，见 `outline` 模块）。
    pub(crate) fn open_with(file: &FontFile, pin_weight: bool) -> Option<Face> {
        Self::open_as(file, pin_weight.then_some(0))
    }

    /// 按真粗体打开 `file`（相对常规字重偏移 `base_shift` 增加粗体字重，优先走可变字体 `wght` 轴或
    /// 同族粗体文件）。
    ///
    /// 仅当确实获得明显更重的真实字形（字重增量不少于 [`MIN_BOLD_GAIN`]）时返回 `Some`
    /// （且 `embolden == 0.0`），否则返回 `None` 交由调用方回退到描边模拟粗体。
    pub(crate) fn open_bold(file: &FontFile, base_shift: i16) -> Option<Face> {
        let data = load(&file.path)?;
        let selected = select(&data, file.postscript.as_deref(), file.index)?;
        let font = selected.font;
        let base_shift = f32::from(base_shift);

        // 1. 可变字体（`skrifa` 直接读取轮廓，如 `SFNS.ttf` / `Inter[wght]`）：沿 `wght` 轴加粗。
        if let Some((min, max)) = weight_range(&font) {
            let (coords, gained) = match selected.instance {
                Some(instance) => {
                    let base = (instance.weight(&font) + base_shift).clamp(min, max);
                    let (coords, reached) =
                        instance.shifted(&font, base_shift + BOLD_STEP, (min, max));
                    (coords, reached - base)
                }
                None => {
                    let base = (REGULAR + base_shift).clamp(min, max);
                    let target = (base + BOLD_STEP).clamp(min, max);
                    let coords = coords(font.instance_builder().variations([("wght", target)]));
                    (coords, target - base)
                }
            };
            if gained < MIN_BOLD_GAIN {
                return None;
            }
            return Some(Face {
                font: instance(&font, &coords),
                data,
                index: selected.index,
                coords,
                embolden: 0.0,
            });
        }

        // 2. 静态字族：在同一目录中查找同族粗体文件（如 `SegoeUI-Bold`、`NotoSansCJK-Bold`）。
        let (sibling_file, reached) = sibling(file, &font, BOLD_STEP)?;
        if reached < MIN_BOLD_GAIN {
            return None;
        }
        let mut face = Self::open_as(&sibling_file, Some(0))?;
        face.embolden = 0.0;
        Some(face)
    }

    /// 打开字体；`shift` 为 `None` 时不固定字重，否则是字重的偏移。
    fn open_as(file: &FontFile, shift: Option<i16>) -> Option<Face> {
        let data = load(&file.path)?;
        let selected = select(&data, file.postscript.as_deref(), file.index)?;
        let font = selected.font;
        let wanted = f32::from(shift.unwrap_or(0));
        // 没有字重轴：改用同族中字重更接近的字体。
        if wanted != 0.0
            && weight_range(&font).is_none()
            && let Some((sibling, reached)) = sibling(file, &font, wanted)
            && let Some(mut face) = Self::open_as(&sibling, Some(0))
        {
            face.embolden = (wanted - reached).max(0.0) / BOLD_STEP * crate::BOLD_RATIO;
            return Some(face);
        }
        let (coords, reached) = match (selected.instance, weight_range(&font)) {
            (Some(instance), Some(axis)) if wanted != 0.0 => {
                let (coords, weight) = instance.shifted(&font, wanted, axis);
                (coords, weight - instance.weight(&font))
            }
            (Some(instance), _) => (instance.coords, 0.0),
            (None, Some((min, max))) if shift.is_some() => {
                let weight = (REGULAR + wanted).clamp(min, max);
                let at = coords(font.instance_builder().variations([("wght", weight)]));
                // 轴的范围不含 400 时，以其中最接近 400 的值为基准。
                (at, weight - REGULAR.clamp(min, max))
            }
            (None, _) => (Vec::new(), 0.0),
        };
        let embolden = (wanted - reached).max(0.0) / BOLD_STEP * crate::BOLD_RATIO;
        Some(Face {
            font: instance(&font, &coords),
            data,
            index: selected.index,
            coords,
            embolden,
        })
    }

    /// 轮廓能否按字重调整：字体有 `wght`（字重）轴。
    pub(crate) fn has_weight_axis(&self) -> bool {
        weight_range(&self.font).is_some()
    }
}

/// 返回按归一化坐标 `coords` 实例化的字体。
pub(crate) fn instance(font: &Font, coords: &[i16]) -> Font {
    if coords.iter().all(|&c| c == 0) {
        return font.default_instance();
    }
    let coords = coords.iter().map(|&c| F2Dot14::from_bits(c));
    font.instance_builder().normalized_coords(coords).build()
}

/// 返回 `InstanceBuilder` 构建出的归一化坐标数组。
fn coords(builder: InstanceBuilder) -> Vec<i16> {
    builder
        .build()
        .normalized_coords()
        .iter()
        .map(|c| c.to_bits())
        .collect()
}

/// 打开共享字节 `data` 中下标为 `index` 的字体。
pub(crate) fn open_font(data: &Arc<FontData>, index: u32) -> Option<Font> {
    let shared: Arc<dyn AsRef<[u8]> + Send + Sync> = data.clone();
    Font::new(shared, index)
}

/// 返回 `data` 中包含的字体个数；无法解析为字体或集合时返回 0。
pub(crate) fn font_count(data: &[u8]) -> u32 {
    match FileRef::new(data) {
        Ok(FileRef::Font(_)) => 1,
        Ok(FileRef::Collection(collection)) => collection.len(),
        Err(_) => 0,
    }
}

/// 枚举 `data` 中所有字体及其在集合中的下标。
pub(crate) fn fonts(data: &Arc<FontData>) -> impl Iterator<Item = (u32, Font)> + '_ {
    let count = font_count(data);
    (0..count).filter_map(|index| Some((index, open_font(data, index)?)))
}

/// 返回字符 `c` 在 `font` 中的字形编号；缺失时返回 0。
pub(crate) fn glyph(font: &Font, c: char) -> u16 {
    font.charmap()
        .map_unicode(c)
        .map_or(0, |glyph| glyph.to_u32() as u16)
}

/// 返回 `data` 中下标为 `index` 的字体是否包含 `tag` 表。
pub(super) fn has_table(data: &[u8], index: u32, tag: &[u8; 4]) -> bool {
    skrifa::raw::FontRef::from_index(data, index)
        .is_ok_and(|font| font.table_data(Tag::new(tag)).is_some())
}

/// 返回 `font` 的名字 `id`（优先取英文名，其次第一条记录）。
pub(crate) fn name(font: &Font, id: NameId) -> Option<String> {
    let name = font.names().get(id)?.english_or_first()?;
    Some(name.name().chars().collect())
}

/// 读取字体的本地化字族名（优先中文名称）与可用于检索/解析的别名列表。
pub(crate) fn localized_family_names(font: &Font, primary: &str) -> (Option<String>, Vec<String>) {
    let primary_key = super::font_path::normalize(primary);
    let mut localized_zh: Option<String> = None;
    let mut seen_keys = vec![primary_key.clone()];
    let mut aliases = Vec::new();

    let mut push_alias = |candidate: String| {
        let key = super::font_path::normalize(&candidate);
        if key.is_empty() || seen_keys.contains(&key) {
            return;
        }
        seen_keys.push(key);
        aliases.push(candidate);
    };

    for id in [
        NameId::TYPOGRAPHIC_FAMILY_NAME,
        NameId::FAMILY_NAME,
        NameId::POSTSCRIPT_NAME,
    ] {
        let Some(entries) = font.names().get(id) else {
            continue;
        };
        for entry in entries.iter() {
            let text: String = entry.name().chars().collect();
            let trimmed = text.trim();
            if trimmed.is_empty() || trimmed.starts_with('.') {
                continue;
            }
            let owned = trimmed.to_owned();
            if id != NameId::POSTSCRIPT_NAME
                && super::font_path::normalize(trimmed) != primary_key
                && localized_zh.is_none()
            {
                let is_zh = entry.language().is_some_and(|lang| {
                    lang.chars()
                        .take(2)
                        .collect::<String>()
                        .eq_ignore_ascii_case("zh")
                });
                if is_zh {
                    localized_zh = Some(owned.clone());
                }
            }
            push_alias(owned);
        }
    }

    if let Some(loc) = &localized_zh {
        let loc_key = super::font_path::normalize(loc);
        aliases.retain(|alias| super::font_path::normalize(alias) != loc_key);
    }
    (localized_zh, aliases)
}

/// 返回字体的排版字族名（把同一族各字重归为一族），缺失时退回常规字族名。
pub(crate) fn family(font: &Font) -> Option<String> {
    name(font, NameId::TYPOGRAPHIC_FAMILY_NAME).or_else(|| name(font, NameId::FAMILY_NAME))
}

/// 返回 `wght` 轴的最小值和最大值；没有该轴时返回 `None`。
pub(super) fn weight_range(font: &Font) -> Option<(f32, f32)> {
    let axis = font.axes().get_by_tag(WGHT)?;
    Some((axis.min_value(), axis.max_value()))
}

/// 在 `file` 所在的目录中找与 `font` 同族、同样式的字体：字重介于自身与「自身加 `shift`」
/// 之间，且最接近后者。返回该字体和实际得到的字重差。
///
/// 只打开文件名前 [`SIBLING_PREFIX`] 个字符与 `file` 相同的字体文件，包括 `file` 自身。
fn sibling(file: &FontFile, font: &Font, shift: f32) -> Option<(FontFile, f32)> {
    let family_name = family(font)?;
    let attributes = font.default_attributes();
    let own = attributes.weight.value();
    let wanted = own + shift;
    let prefix = name_prefix(&file.path)?;
    let mut best: Option<(FontFile, f32)> = None;
    for entry in std::fs::read_dir(file.path.parent()?).ok()?.flatten() {
        let path = entry.path();
        let is_font = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            ["ttf", "otf", "ttc", "otc"]
                .iter()
                .any(|known| e.eq_ignore_ascii_case(known))
        });
        if !is_font || name_prefix(&path).as_ref() != Some(&prefix) {
            continue;
        }
        let Some(data) = load(&path) else {
            continue;
        };
        let count = font_count(&data);
        for (index, other) in fonts(&data) {
            let other_attributes = other.default_attributes();
            let weight = other_attributes.weight.value();
            let between = weight != own && weight >= own.min(wanted) && weight <= own.max(wanted);
            let closer = best
                .as_ref()
                .is_none_or(|(_, reached)| (wanted - weight).abs() < (shift - reached).abs());
            if between
                && closer
                && (other_attributes.width, other_attributes.style)
                    == (attributes.width, attributes.style)
                && weight_range(&other).is_none()
                && family(&other).as_deref() == Some(family_name.as_str())
            {
                let found = FontFile {
                    path: path.clone(),
                    postscript: postscript_name(&other),
                    index: (count > 1).then_some(index),
                };
                best = Some((found, weight - own));
            }
        }
    }
    best
}

/// 查找同族字体时比较的文件名前缀的长度（字符）。
const SIBLING_PREFIX: usize = 3;

/// 返回文件名的前 [`SIBLING_PREFIX`] 个字符（小写）；不足该长度时返回 `None`。
fn name_prefix(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    let prefix: String = name.chars().take(SIBLING_PREFIX).collect();
    (prefix.chars().count() == SIBLING_PREFIX).then_some(prefix)
}

/// `wght`、`ital`、`slnt` 轴标签。
const WGHT: Tag = Tag::new(b"wght");
const ITAL: Tag = Tag::new(b"ital");
const SLNT: Tag = Tag::new(b"slnt");

/// 常规体的字重。
pub(super) const REGULAR: f32 = 400.0;

/// `BOLD_RATIO` 对应的字重差：常规体 400 到粗体 700。
const BOLD_STEP: f32 = 300.0;

/// 认定找到真实粗体字形的最小字重增量（例如 Regular 400 → Semibold 600 增量为 200）。
const MIN_BOLD_GAIN: f32 = 150.0;

/// 可变字体的一个命名实例。
pub(crate) struct Instance {
    /// 实例的归一化坐标。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) coords: Vec<i16>,
    /// 实例在各轴上的取值，顺序与字体的轴相同。
    values: Vec<f32>,
}

impl Instance {
    /// 构建 `font` 中第 `index` 个命名实例。
    pub(crate) fn new(font: &Font, index: u32) -> Option<Instance> {
        let named = font.named_instances().get(index)?;
        Some(Instance {
            coords: coords(font.instance_builder().named_instance(index)),
            values: named.user_coords().collect(),
        })
    }

    /// 返回实例的字重；没有 `wght` 轴时为 400。
    fn weight(&self, font: &Font) -> f32 {
        let axis = font.axes().get_by_tag(WGHT);
        axis.and_then(|axis| self.values.get(axis.index() as usize).copied())
            .unwrap_or(REGULAR)
    }

    /// 返回字重加 `shift`（限制在 `range` 之内）后的归一化坐标和字重，其余各轴不变。
    fn shifted(&self, font: &Font, shift: f32, range: (f32, f32)) -> (Vec<i16>, f32) {
        let weight = (self.weight(font) + shift).clamp(range.0, range.1);
        let settings = font.axes().iter().zip(&self.values).map(|(axis, &value)| {
            let value = if axis.tag() == WGHT { weight } else { value };
            (axis.tag(), value)
        });
        (coords(font.instance_builder().variations(settings)), weight)
    }
}

/// 可由 `skrifa` + `zeno` 直接读取绘制的字形表：TrueType 轮廓、CFF 轮廓、彩色位图。
pub(super) const GLYPH_TABLES: [&[u8; 4]; 5] = [b"glyf", b"CFF ", b"CFF2", b"sbix", b"CBDT"];

/// 从字体文件中选出的字体。
pub(crate) struct Selected {
    /// 所选字体在文件中的下标。
    pub index: u32,
    /// 选中的字体。
    pub font: Font,
    /// 请求的 PostScript 名是可变字体的命名实例时为该实例；否则为 `None`。
    pub instance: Option<Instance>,
}

/// 返回字体文件数据 `data` 中 PostScript 名为 `postscript`（或集合下标 `index`）的字体。
///
/// 名字先与各字体自身的 PostScript 名比对，再与可变字体的命名实例比对；找不到时按 `index`，
/// 再否则取第一个字体。数据无法解析或选中的字体没有可绘制的字形时返回 `None`。
pub(crate) fn select(
    data: &Arc<FontData>,
    postscript: Option<&str>,
    index: Option<u32>,
) -> Option<Selected> {
    let (index, font, instance) = match postscript.and_then(|ps| find(data, ps)) {
        Some(found) => found,
        None => match index.and_then(|idx| Some((idx, open_font(data, idx)?))) {
            Some((idx, font)) => (idx, font, None),
            None => (0, open_font(data, 0)?, None),
        },
    };
    if !GLYPH_TABLES.iter().any(|tag| has_table(data, index, tag)) {
        return None;
    }
    Some(Selected {
        index,
        font,
        instance,
    })
}

/// 在字体文件数据 `data` 中查找 PostScript 名为 `postscript` 的字体，返回下标、字体和命名实例。
fn find(data: &Arc<FontData>, postscript: &str) -> Option<(u32, Font, Option<Instance>)> {
    let named = |font: &Font| postscript_name(font).as_deref() == Some(postscript);
    if let Some((index, font)) = fonts(data).find(|(_, font)| named(font)) {
        return Some((index, font, None));
    }
    fonts(data).find_map(|(index, font)| {
        let named = font
            .named_instances()
            .iter()
            .find(|inst| instance_postscript(&font, inst.index()).as_deref() == Some(postscript))?;
        let instance = Instance::new(&font, named.index())?;
        Some((index, font, Some(instance)))
    })
}

/// 返回可变字体 `font` 中第 `index` 个命名实例的 PostScript 名；没有时返回 `None`。
pub(super) fn instance_postscript(font: &Font, index: u32) -> Option<String> {
    font.named_instances()
        .get(index)?
        .postscript_name()
        .and_then(|id| name(font, id))
}

/// 返回字体自身的 PostScript 名；字体中没有该名字时返回 `None`。
pub(crate) fn postscript_name(font: &Font) -> Option<String> {
    name(font, NameId::POSTSCRIPT_NAME)
}

/// 返回 `file` 所指字面实际是否为粗体、斜体；打不开时返回 `None`。
pub(crate) fn actual_style(file: &FontFile) -> Option<(bool, bool)> {
    let data = load(&file.path)?;
    let selected = select(&data, file.postscript.as_deref(), file.index)?;
    let attributes = selected.font.default_attributes();
    let mut bold = attributes.weight.value() >= 600.0;
    let mut italic = attributes.style != Style::Normal;
    if let Some(instance) = &selected.instance {
        for (axis, &value) in selected.font.axes().iter().zip(&instance.values) {
            match axis.tag() {
                WGHT => bold = value >= 600.0,
                ITAL | SLNT => italic = value != 0.0,
                _ => {}
            }
        }
    }
    Some((bold, italic))
}

/// 字体文件的内容，见 [`load`]。
pub(crate) type FontData = Vec<u8>;

/// 一份字体文件内容的来源：路径、长度和修改时间都相同时是同一份内容。
#[derive(PartialEq)]
pub(super) struct Source {
    pub(super) path: PathBuf,
    /// 文件的长度（字节）。
    len: u64,
    /// 文件的修改时间；平台不提供时为 `None`。
    modified: Option<SystemTime>,
}

/// 进程中正在使用的字体文件内容：同一个文件只保留一份，各字重、各字号和各窗口共用。
pub(super) static LOADED: Mutex<Vec<(Source, Weak<FontData>)>> = Mutex::new(Vec::new());

/// 返回字体文件 `path` 的内容；无法读取时返回 `None`。
pub(crate) fn load(path: &Path) -> Option<Arc<FontData>> {
    let mut file = File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    let source = Source {
        path: path.to_owned(),
        len: metadata.len(),
        modified: metadata.modified().ok(),
    };
    let lock = || LOADED.lock().unwrap_or_else(PoisonError::into_inner);
    let in_use = |loaded: &[(Source, Weak<FontData>)]| {
        let (_, data) = loaded.iter().find(|(known, _)| *known == source)?;
        data.upgrade()
    };
    if let Some(data) = in_use(&lock()) {
        return Some(data);
    }
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut file, &mut bytes).ok()?;
    let data = Arc::new(bytes);
    let mut loaded = lock();
    loaded.retain(|(_, data)| data.strong_count() > 0);
    if let Some(data) = in_use(&loaded) {
        return Some(data);
    }
    loaded.push((source, Arc::downgrade(&data)));
    Some(data)
}
