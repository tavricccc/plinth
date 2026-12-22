//! 外观设置的测试：字体校验与字号切换异常回归。

use super::*;

#[test]
fn settings_font_name_is_checked_and_can_be_abandoned() {
    let dir = search_folder("settings-font");
    let mut app = app_with(&dir, false);
    app.open_settings();
    app.settings_start_editing(Setting::EditorFont);
    assert_eq!(app.focus, Focus::Setting);

    app.edit_field(|f| {
        f.select_all();
        f.insert("绝对不存在的字体 ZZZ")
    });
    app.settings_commit_field();

    // 字体找不到：按 ↩ 提交时停留在输入框并显示错误，配置退回原值。
    assert!(app.settings.editing.is_some());
    assert_eq!(
        app.settings.error,
        Some((
            Setting::EditorFont,
            "未安装字体「绝对不存在的字体 ZZZ」".to_owned()
        ))
    );

    // 字体列表中逐个检查，写明第一个找不到的字体（第一项是系统中已安装的任一字族）。
    if let Some(family) = plinth_render::installed_fonts().first() {
        let list = format!("{}, 绝对不存在的字体 ZZZ, 另一个 YYY", family.name);
        app.edit_field(|f| {
            f.select_all();
            f.insert(&list)
        });
        app.settings_commit_field();
        assert!(app.settings.editing.is_some());
        assert_eq!(
            app.settings.error.as_ref().map(|e| e.1.as_str()),
            Some("未安装字体「绝对不存在的字体 ZZZ」")
        );
    }

    // 找得到但画不出字形的字体（例如字形只放在 `hvgl` 表中）同样不能提交：渲染层会静默改用
    // 默认字体，界面字体设成这种字体时所有文字都是空白。
    let font = dir.join("hvgl.ttf");
    let mut data = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    data.extend(b"hvgl");
    data.extend([0, 0, 0, 0, 0, 0, 0, 28, 0, 0, 0, 0]);
    std::fs::write(&font, data).unwrap();
    let path = font.to_string_lossy().into_owned();
    app.edit_field(|f| {
        f.select_all();
        f.insert(&path)
    });
    app.settings_commit_field();
    assert!(app.settings.editing.is_some());
    assert_eq!(
        app.settings.error,
        Some((
            Setting::EditorFont,
            format!("不支持字体「{path}」的字形格式")
        ))
    );

    // 配置中原本就是用不了的字体（例如手动改了配置文件）：打开设置时外观页的「代码字体」立即写明原因，
    // 换到编辑器页时同样在「字体」行写明原因。
    app.settings_cancel_field();
    app.close_settings();
    app.config.editor_font = Some(path.clone());
    app.open_settings();
    app.settings_show_page(SettingsPage::Appearance);
    assert!(matches!(&app.settings.error, Some((Setting::CodeFont, _))));
    app.settings_show_page(SettingsPage::Editor);
    assert!(matches!(
        &app.settings.error,
        Some((Setting::EditorFont, _))
    ));
    app.close_settings();
    app.config.editor_font = None;
    app.open_settings();
    app.settings_start_editing(Setting::EditorFont);
    app.edit_field(|f| {
        f.select_all();
        f.insert("绝对不存在的字体 ZZZ")
    });

    // Esc 只放弃本次输入，浮层保持打开，焦点回到浮层。
    app.settings_cancel_field();
    assert!(app.settings.open);
    assert!(app.settings.editing.is_none());
    assert_eq!(app.focus, Focus::Settings);
    assert_eq!(app.config.editor_font, None);

    // 输入到一半就关闭浮层：不完整的名称不保留在配置中。
    app.settings_start_editing(Setting::EditorFont);
    app.edit_field(|f| {
        f.select_all();
        f.insert("JetB")
    });
    assert_eq!(app.config.editor_font.as_deref(), Some("JetB"));
    app.close_settings();
    assert_eq!(app.config.editor_font, None);
    assert_eq!(app.focus, Focus::Editor);

    // 再次打开：从第一页的顶部开始。
    app.open_settings();
    assert_eq!(app.settings.selected, Setting::Language);
    assert_eq!(app.settings_layout().page, SettingsPage::General);
    assert_eq!(app.settings.scroll, 0.0);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn theme_cards_and_accent_dots_apply_on_click() {
    use crate::app::settings::themes::ThemeCard;

    let dir = search_folder("theme-cards");
    let mut app = app_with(&dir, false);
    app.open_settings();
    app.settings_show_page(SettingsPage::Appearance);

    let cards = app.theme_cards();
    let layout = app.settings_layout();
    assert_eq!(layout.theme_cards.len(), cards.len());
    let row = layout.row(Setting::Theme).unwrap().row;
    for card in &layout.theme_cards {
        assert!(card.x >= row.x && card.right() <= row.right());
        assert!(card.y >= row.y && card.bottom() <= row.bottom());
    }
    let at = |wanted: ThemeCard| cards.iter().position(|&card| card == wanted).unwrap();
    let paper = ThemeCard::Builtin {
        dark: false,
        index: 1,
    };
    let slate = ThemeCard::Builtin {
        dark: true,
        index: 1,
    };

    // 点一套主题同时决定明暗。
    click_part(&mut app, SettingsPart::ThemeCard(at(slate)));
    assert_eq!(app.theme_choice, ThemeChoice::Dark);
    assert_eq!(app.config.dark_theme.as_deref(), Some("plinth.slate"));
    assert!(app.palette.dark);
    click_part(&mut app, SettingsPart::ThemeCard(at(paper)));
    assert_eq!(app.theme_choice, ThemeChoice::Light);
    assert!(!app.palette.dark);
    assert_eq!(
        cards
            .iter()
            .filter(|&&card| app.theme_card_active(card))
            .collect::<Vec<_>>(),
        [&paper]
    );

    // 「自动」沿用刚才选过的两套。
    click_part(&mut app, SettingsPart::ThemeCard(0));
    assert_eq!(app.theme_choice, ThemeChoice::Auto);
    assert_eq!(app.chosen_theme(false).meta.id, "plinth.paper");
    assert_eq!(app.chosen_theme(true).meta.id, "plinth.slate");
    assert_eq!(app.theme_card_colors(ThemeCard::Auto).len(), 2);

    // 方向键在卡片之间移动，第一张之前没有别的卡片。
    app.settings.selected = Setting::Theme;
    app.settings_step(false);
    assert_eq!(app.theme_choice, ThemeChoice::Auto);
    app.settings_step(true);
    assert!(app.theme_card_active(cards[1]));

    // 强调色：选色相会取代配置文件中写的颜色，第一个圆点回到主题自己的颜色。
    app.config.ui_accent_color = Some("#123456".to_owned());
    app.settings.scroll = 200.0;
    assert_eq!(app.active_accent_dot(), None);
    click_part(&mut app, SettingsPart::AccentDot(3));
    assert_eq!(app.config.ui_accent_color, None);
    assert_eq!(
        app.config.ui_accent_hue,
        Some(plinth_theme::Hue::ALL[2].id())
    );
    assert_eq!(app.active_accent_dot(), Some(3));
    click_part(&mut app, SettingsPart::AccentDot(0));
    assert_eq!(app.config.ui_accent_hue, None);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn appearance_typography_accent_and_font_picker_ux() {
    use crate::app::settings::FontFilter;

    let maybe_shoot = |app: &mut App, name: &str| {
        if std::env::var_os("PLINTH_SNAPSHOT_DIR").is_some() {
            shoot(app, name);
        } else {
            paint(app);
        }
    };
    let mid = |r: Rect| (r.x + r.w * 0.5, r.y + r.h * 0.5);

    let dir = search_folder("appearance-ux-v2");
    let mut app = app_with(&dir, false);
    app.open_settings();
    app.settings_show_page(SettingsPage::Appearance);
    // 确保主题预设使用清晰可见的强调色以检查强调色存在感与内联色点
    app.set_accent_hue(Some(plinth_theme::Hue::Blue));
    maybe_shoot(&mut app, "v2_01_appearance_light");

    // 1. 验证内容宽度分段控件：[窄 | 标准 | 宽 | 全宽] 与「排版」默认状态恢复按钮
    assert!(app.typography_is_default());
    assert_eq!(app.segmented_index(Setting::ContentWidth), 1);
    let row = app
        .settings_layout()
        .row(Setting::ContentWidth)
        .unwrap()
        .row;
    app.settings.scroll = row.y - app.settings_layout().body.y - 330.0;
    maybe_shoot(&mut app, "v2_01b_appearance_typography");
    {
        let layout = app.settings_layout();
        let segs = layout.segment_rects(Setting::ContentWidth).unwrap();
        assert_eq!(segs.len(), 4);
        let narrow = segs[0];
        click(&mut app, mid(narrow));
        assert_eq!(
            app.config.markdown_text_width,
            Some(plinth_config::TextWidth::Narrow)
        );
        assert_eq!(
            app.markdown_content_width(),
            crate::app::preview::markdown::laid::NARROW_WIDTH
        );
        click_part(&mut app, SettingsPart::Segment(Setting::ContentWidth, 1));
        assert_eq!(
            app.config.markdown_text_width,
            Some(plinth_config::TextWidth::Standard)
        );
    }

    // 2. 验证排版步进器：直接显示带空格单位数值（px/em），支持点击中间数字内联修改与最小/最大边界限制
    assert_eq!(app.setting_value(Setting::MarkdownFontSize).0, "15 px");
    assert_eq!(app.setting_value(Setting::LineHeight).0, "1.5");
    assert_eq!(app.setting_value(Setting::ParagraphSpacing).0, "0.5 em");
    assert_eq!(app.setting_value(Setting::LetterSpacing).0, "0 em");
    let value_rect = StepperParts::new(
        app.settings_layout()
            .row(Setting::MarkdownFontSize)
            .unwrap()
            .control,
    )
    .value;
    click(&mut app, mid(value_rect));
    assert_eq!(app.focus, Focus::Setting);
    assert!(matches!(
        &app.settings.editing,
        Some((Setting::MarkdownFontSize, _))
    ));
    maybe_shoot(&mut app, "v2_03_appearance_stepper_editing");

    app.edit_field(|f| {
        f.select_all();
        f.insert("99");
        true
    });
    app.settings_commit_field();
    assert_eq!(app.config.markdown_font_size, Some(28.0));
    assert!(app.setting_value(Setting::MarkdownFontSize).2);

    app.settings_start_editing(Setting::MarkdownFontSize);
    app.edit_field(|f| {
        f.select_all();
        f.insert("6px");
        true
    });
    app.settings_commit_field();
    assert_eq!(app.config.markdown_font_size, Some(12.0));
    assert!(app.setting_value(Setting::MarkdownFontSize).1);

    app.settings_adjust(Setting::MarkdownFontSize, true);
    assert_eq!(app.config.markdown_font_size, Some(13.0));
    app.settings_adjust(Setting::LineHeight, true);
    assert_eq!(app.setting_value(Setting::LineHeight).0, "1.6");
    assert!(!app.typography_is_default());
    maybe_shoot(&mut app, "v2_01c_appearance_typography_modified");

    // 点击「排版」右侧「恢复默认」后全部排版覆写清空并恢复默认。
    click_part(&mut app, SettingsPart::TypographyReset);
    assert!(app.typography_is_default());
    assert_eq!(app.setting_value(Setting::MarkdownFontSize).0, "15 px");
    assert_eq!(app.setting_value(Setting::LineHeight).0, "1.5");
    assert_eq!(app.segmented_index(Setting::ContentWidth), 1);

    // 深色模式 + 显式强调色外观预览
    app.settings.scroll = 0.0;
    app.set_theme_choice(ThemeChoice::Dark);
    app.set_accent_hue(Some(plinth_theme::Hue::Orange));
    app.settings.scroll = 260.0;
    maybe_shoot(&mut app, "v2_02_appearance_dark");

    // 3. 字体二级页面：5 段国际化 Tab（全部 / 推荐 / 系统 / 衬线 / 等宽）+ 零乱码渲染
    app.set_theme_choice(ThemeChoice::Light);
    app.set_accent_hue(None);
    app.open_font_subpage(Setting::UiFont);
    maybe_shoot(&mut app, "v2_04_font_picker_all");

    app.font_subpage_set_filter(FontFilter::Recommended);
    assert!(!app.filtered_catalog_indices().is_empty());
    maybe_shoot(&mut app, "v2_05_font_picker_recommended");

    app.font_subpage_set_filter(FontFilter::Serif);
    maybe_shoot(&mut app, "v2_06_font_picker_serif");

    app.font_subpage_set_filter(FontFilter::Monospace);
    maybe_shoot(&mut app, "v2_07_font_picker_mono");

    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn own_font_import_select_and_delete() {
    // Isolate the process-wide font catalog and the user's local settings.
    let Some(root) = std::env::var_os("PLINTH_FONT_TEST_ROOT") else {
        let dir = sample_folder("own-fonts");
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("own_font_import_select_and_delete")
            .arg("--nocapture")
            .env("APPDATA", &dir)
            .env("LOCALAPPDATA", &dir)
            .env("PLINTH_FONT_TEST_ROOT", &dir)
            .status()
            .unwrap();
        assert!(status.success());
        std::fs::remove_dir_all(dir).unwrap();
        return;
    };
    let dir = PathBuf::from(root);
    let local = plinth_config::files::fonts_dir().unwrap();
    assert!(local.starts_with(&dir));
    let mut app = app_with(&dir, false);
    app.open_settings_page(Some(SettingsPage::Appearance));
    app.open_font_subpage(Setting::UiFont);
    let source = PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Fonts/arial.ttf");
    app.import_font_file(&source).unwrap();
    if std::env::var_os("PLINTH_SNAPSHOT_DIR").is_some() {
        shoot(&mut app, "v2_08_own_fonts");
    }
    assert!(app.import_font_file(&source).is_err());
    let copy = local.join("arial.ttf");
    let fonts = plinth_render::installed_fonts();
    let idx = fonts
        .iter()
        .position(|f| f.imported_path() == Some(copy.as_path()))
        .unwrap();
    assert!(!app.filtered_catalog_indices().contains(&idx));
    paint(&mut app);
    click_part(&mut app, SettingsPart::FontCatalogRow(idx));
    assert_eq!(app.active_font_chain_position(&fonts[idx].name), Some(0));
    for slot in [Setting::BodyFont, Setting::HeadingFont, Setting::EditorFont] {
        app.apply_font_chain(slot, vec![fonts[idx].name.clone()])
            .unwrap();
    }
    paint(&mut app);
    click_part(&mut app, SettingsPart::FontDelete(idx));
    assert!(!copy.exists());
    assert!(source.exists());
    for slot in [
        Setting::UiFont,
        Setting::BodyFont,
        Setting::HeadingFont,
        Setting::EditorFont,
    ] {
        assert!(app.font_chain_for(slot).is_empty());
    }
    paint(&mut app);
    assert!(
        app.settings_layout()
            .font_subpage_layout
            .unwrap()
            .own_rows
            .is_empty()
    );
}
