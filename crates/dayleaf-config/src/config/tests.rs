//! [`Config`] 的测试：各节的读入、校验、问题报告、序列化，以及写回时保留不认识的键。

use super::*;

#[test]
fn project_configs_read_format_and_ignore_retired_attribution() {
    let (config, problems) = Config::parse_project(
        r#"{
                "format": { "onSave": true, "commands": { "TypeScript": "biome format --stdin-file-path={file}" } },
                "attribution": { "enabled": true, "showHighlights": false },
                "editor": { "size": 30 }
            }"#,
    );
    assert_eq!(config.format_on_save, Some(true));
    assert_eq!(
        config.format_commands.get("typescript").map(String::as_str),
        Some("biome format --stdin-file-path={file}")
    );
    assert_eq!(config.editor_size, None, "项目改不了编辑器的字号");
    assert_eq!(
        problems,
        ["项目设置仅支持 format 和 markdown，已忽略 editor"]
    );
    assert!(!Config::parse_project("[]").1.is_empty());

    let dir = std::env::temp_dir().join(format!("dayleaf-project-config-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(Config::load_project(&dir).is_none());
    std::fs::create_dir_all(dir.join(".dayleaf")).unwrap();
    std::fs::write(
        project_config_path(&dir),
        r#"{"format": {"onSave": false}, "attribution": {"enabled": false}}"#,
    )
    .unwrap();
    let (config, problems) = Config::load_project(&dir).unwrap();
    assert_eq!((config.format_on_save, problems.len()), (Some(false), 0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn malformed_json_does_not_panic() {
    for text in [
        "",
        "{",
        "[]",
        "null",
        r#"{"a" 1}"#,
        r#"{"a": }"#,
        r#"{"editor": {"size": 14}} 后面还有东西"#,
        // 扁平的点号键不被识别：报告中出现「无法识别 editor.size」。
        r#"{"editor.size": 14}"#,
        "{\"editor.font\": \"Menlo\n\"}",
    ] {
        let (config, problems) = Config::parse(text);
        assert!(!problems.is_empty(), "{text:?} 应该报错");
        assert_eq!(config, Config::default(), "{text:?} 应该退回默认值");
    }
}

/// 已移除的终端的设置还在旧配置里时不提示。
#[test]
fn retired_sections_are_ignored_quietly() {
    let (config, problems) = Config::parse(r#"{"terminal": {"enabled": true, "size": 12}}"#);
    assert_eq!(config, Config::default());
    assert!(problems.is_empty(), "{problems:?}");
}

/// 已移除的图片目录、标签栏、扩展等设置还在旧配置里时不提示。
#[test]
fn retired_keys_are_ignored_quietly() {
    let text = r##"{"markdown": {"imageFolder": "media", "imagePathStyle": "absolute"},
        "ui": {"persistentTabs": true, "tabBarMode": "always", "tabStyle": "pill", "accentColor": "#285E50"},
        "tree": {"previewOnClick": true},
        "editor": {"quitOnLastWindowClose": false},
        "experimental": {"extensions": true}}"##;
    let (config, problems) = Config::parse(text);
    assert_eq!(config, Config::default());
    assert!(problems.is_empty(), "{problems:?}");
}

/// 以前可以为深浅各选一套主题：内置的换成对应的深浅，导入的换成自动，都不提示。
#[test]
fn old_themes_become_an_appearance() {
    for (text, expected) in [
        (
            r#"{"theme": "light", "lightTheme": "dayleaf-paper"}"#,
            ThemeChoice::Light,
        ),
        (
            r#"{"theme": "light", "lightTheme": "dayleaf.sheet-day", "darkTheme": "mine"}"#,
            ThemeChoice::Light,
        ),
        (r#"{"theme": "light"}"#, ThemeChoice::Light),
        (
            r#"{"theme": "dark", "darkTheme": "ember"}"#,
            ThemeChoice::Dark,
        ),
        (
            r#"{"theme": "dark", "darkTheme": "same-as-light"}"#,
            ThemeChoice::Dark,
        ),
        (
            r#"{"theme": "auto", "lightTheme": "dayleaf-paper"}"#,
            ThemeChoice::Auto,
        ),
        (
            r#"{"theme": "light", "lightTheme": "someone.solarized"}"#,
            ThemeChoice::Auto,
        ),
        (
            r#"{"theme": "dark", "darkTheme": "dracula-theme.theme-dracula"}"#,
            ThemeChoice::Auto,
        ),
    ] {
        let (config, problems) = Config::parse(text);
        assert_eq!(config.theme, Some(expected), "{text}");
        assert!(problems.is_empty(), "{problems:?}");
    }
    let (config, problems) = Config::parse(r#"{"lightTheme": "someone.solarized"}"#);
    assert_eq!((config.theme, problems.len()), (None, 0));

    // 写回以后旧的键不再影响新的选择。
    let old = Json::parse(r#"{"theme": "dark", "darkTheme": "someone.night"}"#).unwrap();
    let old = old.as_object().unwrap();
    let base = Config::parse(r#"{"theme": "dark", "darkTheme": "someone.night"}"#).0;
    let converted = Config::parse(&base.render(Some((old, &base)))).0;
    assert_eq!(converted.theme, Some(ThemeChoice::Auto));
    let mut chosen = base.clone();
    chosen.theme = Some(ThemeChoice::Dark);
    let saved = Config::parse(&chosen.render(Some((old, &base)))).0;
    assert_eq!(saved.theme, Some(ThemeChoice::Dark));
}

#[test]
fn round_trips_through_json() {
    let config = Config {
        editor_font: Some("Menlo".to_string()),
        editor_size: Some(14.0),
        ui_font: Some("「带引号」的字体".to_string()),
        ui_size: Some(12.5),
        ui_zoom: Some(150),
        ui_native_title_bar: Some(true),
        ui_menu_button: Some(false),
        ui_animations: Some(false),
        ui_layout_preset: Some(LayoutPreset::Workbench),
        ui_icon_style: Some(IconStyle::Filled),
        ui_hide_markdown_extension: Some(true),
        ui_tree_menu_style: Some(TreeMenuStyle::NoteFirst),
        ui_sidebar_auto_peek: Some(false),
        ui_sidebar_density: Some(UiDensity::Comfortable),
        ui_outline_side: Some(OutlineSide::Right),
        ui_accent_hue: Some(6),
        ui_global_capture_shortcut: Some(true),
        ui_word_count_unit: Some(WordCountUnit::Characters),
        status_bar_show_words: Some(false),
        status_bar_show_lines: Some(false),
        status_bar_show_read_time: Some(false),
        status_bar_show_modified: Some(false),
        status_bar_show_created: Some(true),
        status_bar_date_format: Some(StatusBarDateFormat::FullDateTime),
        status_bar_mode: Some(StatusBarMode::Bar),
        status_bar_show_position: Some(false),
        status_bar_show_save_state: Some(false),
        status_bar_show_spell_check: Some(false),
        status_bar_show_encoding: Some(true),
        status_bar_show_backlinks: Some(true),
        status_bar_show_focus: Some(false),
        status_bar_show_typewriter: Some(false),
        status_bar_show_text_direction: Some(true),
        status_bar_show_selection: Some(false),
        status_bar_auto_fade: Some(true),
        smooth_scrolling: Some(false),
        tab_width: Some(8),
        auto_save: Some(AutoSave::AfterDelay),
        hot_exit: Some(false),
        confirm_close: Some(true),
        restore_folder: Some(false),
        startup_behavior: Some(StartupBehavior::RestoreFolders),
        external_file_open: Some(ExternalFileOpen::NewWindow),
        default_file_location: Some("/tmp/notes".to_string()),
        open_folder_in_new_window: Some(true),
        sticky_scroll: Some(false),
        word_wrap: Some(true),
        whole_lines: Some(true),
        minimap: Some(true),
        outline: Some(false),
        render_whitespace: Some(RenderWhitespace::Trailing),
        diff_inline: Some(true),
        line_numbers: Some(false),
        status_bar: Some(false),
        restore_window: Some(false),
        theme: Some(ThemeChoice::Dark),
        language: Some(LocaleChoice::Fixed(dayleaf_i18n::Locale::EnUs)),
        markdown_remote_images: Some(false),
        markdown_text_width: Some(TextWidth::Wide),
        markdown_body_font: Some("PingFang SC".to_string()),
        markdown_note_font: Some("Swei Inter".to_string()),
        markdown_fetch_link_titles: Some(false),
        markdown_heading_font: Some("Noto Serif CJK SC".to_string()),
        markdown_custom_font_size: Some(true),
        markdown_font_size: Some(18.0),
        markdown_line_height: Some(1.7),
        markdown_content_width: Some(800),
        markdown_paragraph_spacing: Some(1.25),
        markdown_first_line_indent: Some(2),
        markdown_text_direction: Some(TextDirection::Rtl),
        markdown_letter_spacing: Some(-0.02),
        markdown_line_numbers: Some(false),
        markdown_code_line_numbers: Some(true),
        markdown_shortcuts: Some(false),
        markdown_focus: Some(FocusMode::Paragraph),
        markdown_typewriter: Some(true),
        markdown_typewriter_sync_focus: Some(true),
        markdown_auto_space_cjk: Some(true),
        markdown_auto_pair_cjk: Some(false),
        markdown_corner_quotes: Some(true),
        markdown_cjk_shortcuts: Some(false),
        markdown_smart_quotes: Some(true),
        markdown_smart_dashes: Some(true),
        markdown_text_replacements: Some(true),
        markdown_link_click: Some(LinkClickBehavior::Open),
        markdown_copy_as_markdown: Some(false),
        markdown_paste_html_as_markdown: Some(false),
        markdown_spell_check: Some(true),
        markdown_spell_auto_correct: Some(true),
        markdown_spell_check_dictionary: Some(vec!["Dayleaf".to_owned()]),
        markdown_preserve_line_breaks: Some(true),
        markdown_strict_mode: Some(false),
        markdown_front_matter_view: Some(FrontMatterView::Source),
        markdown_hide_empty_front_matter: Some(true),
        markdown_bullet_marker: Some(BulletMarker::Asterisk),
        markdown_ext_highlight: Some(false),
        markdown_ext_super_sub: Some(true),
        markdown_ext_wiki_links: Some(false),
        markdown_ext_footnotes: Some(false),
        markdown_ext_callouts: Some(false),
        markdown_ext_comments: Some(false),
        markdown_code_word_wrap: Some(false),
        markdown_math_enabled: Some(true),
        markdown_math_single_dollar: Some(false),
        markdown_math_latex_delimiters: Some(false),
        markdown_task_strikethrough: Some(false),
        markdown_ext_emoji: Some(false),
        markdown_ext_autolink: Some(false),
        markdown_ext_toc: Some(false),
        markdown_table_horizontal_scroll: Some(false),
        markdown_math_align: Some(MathAlign::Left),
        markdown_mermaid_enabled: Some(false),
        markdown_diagram_collapse_tall: Some(false),
        markdown_new_doc_default_h1: Some(true),
        markdown_collapse_tall_blocks: Some(true),
        markdown_heading_shortcuts_typora: Some(true),
        markdown_selection_toolbar: Some(false),
        markdown_hide_syntax: Some(true),
        markdown_auto_pair: Some(false),
        markdown_tab_escape: Some(false),
        markdown_image_name: Some("${date}".to_string()),
        markdown_compress_images: Some(false),
        markdown_image_quality: Some(70),
        markdown_escape_image_url: Some(true),
        markdown_image_localize_remote: Some(true),
        markdown_drop_file_action: Some(DropFileAction::InsertLink),
        update_auto_check: Some(false),
        update_channel: Some(UpdateChannel::Beta),
        confirm_drag_and_drop: Some(false),
        compact_folders: Some(false),
        drop_folder: Some(FolderDrop::Add),
        system_proxy: Some(false),
        network_proxy: Some("http://127.0.0.1:7890".to_owned()),
        shortcuts: [
            ("quickOpen".to_owned(), vec!["cmd+p".to_owned()]),
            ("format".to_owned(), Vec::new()),
        ]
        .into(),
        format_on_save: Some(false),
        format_on_save_exclude: vec!["markdown".to_string(), "yaml".to_string()],
        files_exclude: vec!["**/generated".to_owned(), "*.trace".to_owned()],
        remember_recent_files: Some(false),
        files_visibility: Some(FileTreeVisibility::SupportedOnly),
        default_line_ending: Some(DefaultEol::CrLf),
        insert_final_newline: Some(true),
        confirm_delete: Some(false),
        trash_destination: Some(TrashDestination::WorkspaceTrash),
        default_file_extension: Some(DefaultNoteExt::Markdown),
        default_file_name: Some(DefaultFileName::FirstHeading),
        file_tree_sort_order: Some(FileTreeSortOrder::ModifiedDesc),
        auto_update_links_on_rename: Some(LinkUpdatePolicy::Ask),
        format_commands: BTreeMap::from([(
            "python".to_string(),
            "sh -c 'ruff format - | cat'".to_string(),
        )]),
        fix_on_save: Some(true),
        fix_commands: BTreeMap::from([("python".to_string(), "ruff check --fix -".to_string())]),
        experimental_agent: Some(true),
        import_localize_images: Some(false),
        import_open_after: Some(false),
        export_pdf_page_size: Some(PdfPageSize::A5),
        export_pdf_include_outline: Some(false),
        export_pdf_header_footer: Some(false),
        export_image_scale: Some(ExportImageScale::ThreeX),
        export_html_inline_assets: Some(false),
        export_markdown_front_matter: Some(FrontMatterExport::Strip),
        export_markdown_wikilinks_to_relative: Some(false),
        export_after_action: Some(ExportAfterAction::RevealInFolder),
        export_pandoc_path: Some("/usr/local/bin/pandoc".to_string()),
        sync_conflict_policy: Some(SyncConflictPolicy::AlwaysAsk),
    };

    let (parsed, problems) = Config::parse(&config.to_json());
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(parsed, config);

    // 手写的小数写回后保持原样：`f32` 按最短十进制写法输出，不补成 `12.300000190734863`。
    let odd = Config {
        editor_size: Some(12.3),
        ..Config::default()
    };
    assert!(
        odd.to_json().contains("\"size\": 12.3\n"),
        "{}",
        odd.to_json()
    );
}

/// 用过扩展的人升级后：旧开关不提示，保存设置也不动扩展目录和它的状态文件。
#[test]
fn leftovers_of_extensions_are_quiet_and_stay_on_disk() {
    let dir =
        std::env::temp_dir().join(format!("dayleaf-config-extensions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manifest = dir.join("extensions/letters/dayleaf-extension.toml");
    let state = dir.join("extensions-state.json");
    std::fs::create_dir_all(manifest.parent().unwrap()).unwrap();
    std::fs::write(&manifest, "id = \"letters\"").unwrap();
    std::fs::write(&state, r#"{"active_locale": "letters:fr"}"#).unwrap();
    let path = dir.join("config.json");
    std::fs::write(&path, r#"{"experimental": {"extensions": true}}"#).unwrap();

    let (mut config, problems) = Config::load_from(&path);
    assert!(problems.is_empty(), "{problems:?}");
    let base = config.clone();
    config.tab_width = Some(2);
    assert_eq!(config.save_to(&path, &base).unwrap().backup, None);
    let (saved, problems) = Config::load_from(&path);
    assert_eq!(saved, config);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(manifest.is_file() && state.is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saving_keeps_keys_this_version_does_not_know() {
    let dir = std::env::temp_dir().join(format!("dayleaf-config-merge-{}", std::process::id()));
    let path = dir.join("config.json");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        &path,
        r#"{"editor": {"size": 99, "font": "Menlo", "future": [1]}, "ui": 3, "later": {"a": 1}}"#,
    )
    .unwrap();

    let (mut config, problems) = Config::load_from(&path);
    assert_eq!(problems.len(), 4, "{problems:?}");
    let base = config.clone();
    config.editor_font = None;
    config.tab_width = Some(2);
    assert_eq!(config.save_to(&path, &base).unwrap().backup, None);

    let text = std::fs::read_to_string(&path).unwrap();
    let root = Json::parse(&text).unwrap();
    let root = root.as_object().unwrap();
    let editor = root["editor"].as_object().unwrap();
    // 不认识的键原样保留。修改过的项以内存中的设置为准：改了值的写新值，清除的不再写出。
    // 读入时忽略的值（`size: 99`）没有修改，原样保留，下次启动时仍然报告。
    assert_eq!(editor["future"], Json::Array(vec![Json::Number(1.0)]));
    assert_eq!(editor["tabWidth"], Json::Number(2.0));
    assert!(!editor.contains_key("font"));
    assert_eq!(editor["size"], Json::Number(99.0));
    assert_eq!(root["ui"], Json::Number(3.0));
    assert_eq!(root["later"], Json::object([("a", Json::Number(1.0))]));
    assert!(!path.with_extension("json.bak").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saving_writes_only_what_changed_and_keeps_edits_made_meanwhile() {
    let dir = std::env::temp_dir().join(format!("dayleaf-config-edits-{}", std::process::id()));
    let path = dir.join("config.json");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, r#"{"editor": {"size": 13, "font": "Menlo"}}"#).unwrap();
    let (mut config, _) = Config::load_from(&path);
    let base = config.clone();

    // 程序运行期间，用户在其他位置修改了文件：改了字号，删除了字体，增加了主题。
    let edited = r#"{"editor": {"size": 16}, "theme": "dark", "ui": {"size": 14}}"#;
    std::fs::write(&path, edited).unwrap();
    // 设置页同时修改了自动换行和界面字号：只写入这两项，手动修改的项保留。
    // 两边都修改的项（界面字号）以设置页的值为准。
    config.word_wrap = Some(true);
    config.ui_size = Some(12.0);
    let saved = config.save_to(&path, &base).unwrap();

    let expected = Config {
        editor_size: Some(16.0),
        ui_size: Some(12.0),
        word_wrap: Some(true),
        theme: Some(ThemeChoice::Dark),
        ..Config::default()
    };
    assert_eq!(
        saved,
        Saved {
            config: expected.clone(),
            backup: None
        }
    );
    assert_eq!(Config::load_from(&path), (expected, Vec::new()));

    // 文件已被删除：只写入修改的那一项，内存中的其余设置不再写回。
    std::fs::remove_file(&path).unwrap();
    let mut config = saved.config.clone();
    config.tab_width = Some(4);
    let saved = config.save_to(&path, &saved.config).unwrap();
    let expected = Config {
        tab_width: Some(4),
        ..Config::default()
    };
    assert_eq!(saved.config, expected);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), expected.to_json());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saving_over_an_unreadable_file_backs_it_up_first() {
    let dir = std::env::temp_dir().join(format!("dayleaf-config-backup-{}", std::process::id()));
    let path = dir.join("config.json");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // 缺少右括号：整份文件无法解析，读入时退回默认设置。
    let broken = "{\"editor\": {\"font\": \"Menlo\"}";
    std::fs::write(&path, broken).unwrap();

    let (mut config, problems) = Config::load_from(&path);
    assert_eq!(config, Config::default());
    assert_eq!(problems.len(), 1);
    let base = config.clone();
    config.word_wrap = Some(true);
    let backup = config.save_to(&path, &base).unwrap().backup.unwrap();

    assert_eq!(backup.path, path.with_extension("json.bak"));
    assert!(!backup.comments);
    assert_eq!(std::fs::read_to_string(&backup.path).unwrap(), broken);
    assert_eq!(Config::load_from(&path), (config.clone(), Vec::new()));
    // 新文件能读懂，之后的保存不再备份。
    assert_eq!(config.save_to(&path, &config).unwrap().backup, None);

    // 只有空白的文件没有可丢的内容，不备份。
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, " \n").unwrap();
    assert_eq!(config.save_to(&path, &base).unwrap().backup, None);
    assert!(!path.with_extension("json.bak").exists());

    let _ = std::fs::remove_dir_all(&dir);
}
