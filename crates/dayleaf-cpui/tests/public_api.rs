//! 以外部消费方视角验证 `dayleaf-cpui` 全部公开 API 契约的离屏集成测试。

use std::borrow::Cow;
use std::cell::Cell;

use dayleaf_cpui::widgets::{
    self, Badge, BadgeTone, Button, ButtonKind, ButtonSpec, Card, Checkbox, IconButton, SearchBox,
    Segmented, Select, Stepper, Switch, SwitchState,
};
use dayleaf_cpui::{
    ButtonVariants, CardFrame, Disableable, Elevation, FrameInput, HitMap, InputModality,
    PointPlacement, PopoverOptions, ScrollMetrics, ScrollbarSpec, Selectable, Sizable,
    SubmenuPlacement, SurfaceCache, TextBasis, Theme, UiCtx, VisibleWindow, Widget, box_, custom,
    divider, hstack, place_at_point, place_below_or_above, place_submenu, render, render_dirty,
    render_with_input, text, virtual_list, vstack, wrap_text,
};
use dayleaf_render::{Color, FontKind, Rect, Renderer};

fn test_theme() -> Theme {
    Theme::default_light()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Close,
    Row(usize),
    Cancel,
    Confirm,
}

#[test]
fn external_consumer_end_to_end_dialog_virtual_list_cache_and_dirty_paint() {
    let mut renderer = Renderer::offscreen(480.0, 320.0, 1.0, Color::hex(0xf5f5f5), None, None)
        .expect("offscreen renderer initializes");
    let metrics = renderer.metrics(FontKind::Ui, 13.0);
    let basis = TextBasis {
        ui_size: 13.0,
        x_height: metrics.x_height,
        cap_height: metrics.cap_height,
    };
    let theme = test_theme();

    // 1. 弹出层与子菜单定位原语。
    let viewport = Rect::new(0.0, 0.0, 480.0, 320.0);
    let popover = place_below_or_above(
        Rect::new(20.0, 260.0, 2.0, 18.0),
        viewport,
        (220.0, 120.0),
        PopoverOptions {
            margin: 8.0,
            gap: 4.0,
            ..PopoverOptions::default()
        },
    );
    assert_eq!(popover.y, 136.0);

    let menu = place_at_point(
        viewport,
        (160.0, 100.0),
        PointPlacement {
            point: (450.0, 40.0),
            margin: 8.0,
            right_aligned: true,
            anchor_y_offset: 0.0,
        },
    );
    let sub = place_submenu(
        viewport,
        (140.0, 80.0),
        SubmenuPlacement {
            parent_card: menu,
            trigger_row: Rect::new(menu.x, menu.y + 24.0, menu.w, 24.0),
            margin: 8.0,
            overlap: 2.0,
            pad_y: 4.0,
        },
    );
    assert!(sub.x < menu.x);

    // 2. 折行工具与滚动几何原语。
    let wrapped = wrap_text("hello world cpui", 60.0, |s| s.len() as f32 * 8.0);
    assert!(wrapped.len() >= 2);
    let scroll = ScrollMetrics::new(140.0, 240_000.0, 2_400.0);
    assert_eq!(scroll.ensure_visible(2_520.0, 24.0), 2_404.0);
    let spec = ScrollbarSpec {
        thickness: 6.0,
        inset: 3.0,
        end_margin: 4.0,
        min_thumb: 24.0,
    };
    assert!(
        spec.vertical_thumb(Rect::new(0.0, 0.0, 300.0, 140.0), 2_400.0, 240_000.0)
            .is_some()
    );

    // 3. 声明式弹窗 + 10,000 行虚拟列表 + 帧间快照缓存 + 局部脏区重绘。
    let dialog_bounds = Rect::new(40.0, 20.0, 400.0, 260.0);
    let mut cache = SurfaceCache::default();
    let mut built_rows = 0usize;
    let mut hits = HitMap::new();

    renderer.draw(|frame| {
        let window = VisibleWindow::fixed(10_000, 24.0, 140.0, 2_400.0);
        let list = virtual_list(window, |i| {
            built_rows += 1;
            hstack()
                .w_full()
                .h(24.0)
                .px(12.0)
                .items_center()
                .flex_shrink(0.0)
                .hit(Action::Row(i))
                .child(text(format!("条目 #{i}")).text_size(13.0).color(theme.text))
        })
        .h(140.0);

        let dialog = vstack()
            .w_full()
            .h_full()
            .bg(Color::hex(0xffffff))
            .rounded(10.0)
            .card_frame(CardFrame {
                shadow: Color::hex(0x000000).alpha(0.18),
                border_base: Color::hex(0xffffff),
                border: Color::hex(0xd4d4d4),
            })
            .child(box_().w_full().h(44.0).child(widgets::dialog_header(
                &theme,
                13.0,
                "万行列表",
                Action::Close,
            )))
            .child(divider(Color::hex(0xe5e7eb)))
            .child(list)
            .child(divider(Color::hex(0xe5e7eb)))
            .child(
                box_()
                    .w_full()
                    .h(44.0)
                    .px(theme.panel_pad)
                    .child(widgets::dialog_footer(
                        &theme,
                        (13.0, 12.0),
                        None,
                        ButtonSpec {
                            label: Cow::Borrowed("取消"),
                            kind: ButtonKind::Normal,
                            enabled: true,
                            action: Action::Cancel,
                        },
                        ButtonSpec {
                            label: Cow::Borrowed("确定"),
                            kind: ButtonKind::Primary,
                            enabled: true,
                            action: Action::Confirm,
                        },
                    )),
            );

        hits = render(frame, basis, dialog_bounds, dialog);
        cache.capture(frame, viewport, 1u32);
    });

    assert!(built_rows <= 7, "only visible rows built, got {built_rows}");
    assert!(hits.rect_of(&Action::Row(100)).is_some());
    assert!(hits.rect_of(&Action::Confirm).is_some());

    // 下一帧命中快照缓存，并只重绘局部脏区。
    let left_painted = Cell::new(0usize);
    let right_painted = Cell::new(0usize);
    renderer.draw(|frame| {
        assert!(cache.restore(frame, viewport, &1u32, Color::hex(0).alpha(0.0)));
        let strip = hstack::<()>()
            .w(200.0)
            .h(32.0)
            .child(custom((100.0, 32.0), |_, _, _| {
                left_painted.set(left_painted.get() + 1);
            }))
            .child(custom((100.0, 32.0), |_, _, _| {
                right_painted.set(right_painted.get() + 1);
            }));
        let _ = render_dirty(
            frame,
            basis,
            Rect::new(0.0, 0.0, 200.0, 32.0),
            Rect::new(110.0, 0.0, 80.0, 32.0),
            strip,
        );
    });
    assert_eq!(cache.reuses(), 1);
    assert_eq!(left_painted.get(), 0);
    assert_eq!(right_painted.get(), 1);
    cache.clear();
    assert!(!cache.is_valid());
}

#[test]
fn occlude_blocks_underlying_hover_and_hits() {
    let mut renderer = Renderer::offscreen(240.0, 160.0, 1.0, Color::hex(0xf5f5f5), None, None)
        .expect("offscreen renderer initializes");
    let metrics = renderer.metrics(FontKind::Ui, 13.0);
    let basis = TextBasis {
        ui_size: 13.0,
        x_height: metrics.x_height,
        cap_height: metrics.cap_height,
    };
    let area = Rect::new(0.0, 0.0, 240.0, 160.0);

    // 验证手工构建的 HitMap 遮挡语义：铺在底层动作上方但无 `action` 的 `.occlude()` 会屏蔽底层命中。
    let mut layered_hits = HitMap::new();
    layered_hits.push(Rect::new(0.0, 0.0, 200.0, 140.0), "under");
    layered_hits.push_occlude(Rect::new(20.0, 20.0, 160.0, 100.0));
    layered_hits.push(Rect::new(30.0, 30.0, 50.0, 24.0), "over-btn");
    assert_eq!(layered_hits.at(10.0, 10.0), Some(&"under"));
    assert_eq!(layered_hits.at(100.0, 80.0), None);
    assert_eq!(layered_hits.at(40.0, 40.0), Some(&"over-btn"));

    // 再验证 `resolve_hovered_nodes` 在像素级别对覆盖层下方节点的阻断效果。
    let _ = area;
    let modal_area = Rect::new(0.0, 0.0, 200.0, 120.0);
    let render_stacked =
        |renderer: &mut Renderer, overlay_occludes: bool| -> (Vec<u8>, HitMap<&'static str>) {
            let mut hits = HitMap::new();
            renderer.invalidate();
            renderer.draw(|frame| {
                // 底层节点（x=0..200, y=0..40）与紧贴的负边距覆盖卡片重叠。
                let overlay = vstack()
                    .mt(-40.0)
                    .w(200.0)
                    .h(80.0)
                    .bg(Color::hex(0x000000).alpha(0.0))
                    .when(overlay_occludes, |n| n.occlude())
                    .child(box_().size(40.0, 20.0).hit("front-btn"));
                let root = vstack()
                    .w(200.0)
                    .h(120.0)
                    .child(
                        box_()
                            .w(200.0)
                            .h(40.0)
                            .bg(Color::hex(0xe2e8f0))
                            .hover(|s| s.bg(Color::hex(0xef4444)))
                            .hit("back-btn"),
                    )
                    .child(overlay);
                hits = render_with_input(
                    frame,
                    basis,
                    modal_area,
                    root,
                    FrameInput::pointer(Some((120.0, 20.0))),
                );
            });
            let mut rgba = Vec::new();
            renderer.image().unwrap().write_rgba(&mut rgba);
            (rgba, hits)
        };

    let (blocked_pixels, blocked_hits) = render_stacked(&mut renderer, true);
    assert_eq!(blocked_hits.at(120.0, 20.0), None);
    let (leaked_pixels, leaked_hits) = render_stacked(&mut renderer, false);
    assert_eq!(leaked_hits.at(120.0, 20.0), Some(&"back-btn"));
    assert_ne!(blocked_pixels, leaked_pixels);
}

#[test]
fn builder_widgets_conformance_with_ui_ctx_and_semantic_theme() {
    let mut renderer = Renderer::offscreen(560.0, 480.0, 1.0, Color::hex(0xf8fafc), None, None)
        .expect("offscreen renderer initializes");
    let metrics = renderer.metrics(FontKind::Ui, 13.0);
    let basis = TextBasis {
        ui_size: 13.0,
        x_height: metrics.x_height,
        cap_height: metrics.cap_height,
    };
    let light = Theme::default_light();

    let area = Rect::new(8.0, 8.0, 544.0, 464.0);
    let search_drawn = Cell::new(false);

    let build_panel = |theme: &Theme| {
        let ctx = UiCtx::new(theme, basis, 13.0, 11.5);
        let badges = hstack()
            .gap(6.0)
            .child(Badge::new("Neutral").small().build(ctx))
            .child(Badge::new("Accent").tone(BadgeTone::Accent).build(ctx))
            .child(Badge::new("Success").tone(BadgeTone::Success).build(ctx))
            .child(Badge::new("Warning").tone(BadgeTone::Warning).build(ctx))
            .child(
                Badge::new("Danger")
                    .tone(BadgeTone::Danger)
                    .large()
                    .build(ctx),
            );

        let buttons = hstack()
            .gap(6.0)
            .child(Button::new("Primary", "btn-primary").primary().build(ctx))
            .child(
                Button::new("Secondary", "btn-secondary")
                    .secondary()
                    .build(ctx),
            )
            .child(Button::new("Ghost", "btn-ghost").ghost().small().build(ctx))
            .child(Button::new("Danger", "btn-danger").danger().build(ctx))
            .child(
                Button::new("Disabled", "btn-disabled")
                    .primary()
                    .disabled(true)
                    .build(ctx),
            );

        let folder_row = hstack()
            .w_full()
            .h(28.0)
            .px(8.0)
            .items_center()
            .justify_between()
            .group("folder-row")
            .hit("folder-row")
            .child(text("Workspace").text_size(13.0).color(theme.text))
            .child(
                IconButton::close("folder-close")
                    .small()
                    .visible_on_group_hover("folder-row")
                    .build(ctx),
            );

        let controls = vstack()
            .gap(8.0)
            .child(Checkbox::new("Remember", true, "check").build(ctx))
            .child(
                Checkbox::new("Locked", false, "check-disabled")
                    .disabled(true)
                    .build(ctx),
            )
            .child(
                hstack()
                    .gap(12.0)
                    .items_center()
                    .child(Switch::new(false, "sw-on").selected(true).build(ctx))
                    .child(Switch::new(true, "sw-off").disabled(true).build(ctx)),
            )
            .child(
                Segmented::new(&["One", "Two", "Three"], 1, |i| match i {
                    0 => "seg-a",
                    1 => "seg-b",
                    _ => "seg-c",
                })
                .build(ctx),
            )
            .child(
                Select::new("Theme", "sel")
                    .width(180.0)
                    .swatch(theme.accent)
                    .build(ctx),
            )
            .child(
                Stepper::new("14px", ("s-dec", "s-ed", "s-inc"))
                    .can_decrease(false)
                    .build(ctx),
            )
            .child(
                SearchBox::new(|_frame, _rect, _clip| {
                    search_drawn.set(true);
                })
                .focused(true)
                .clear_action("search-clear")
                .build(ctx),
            );

        Card::new(
            vstack()
                .w_full()
                .gap(10.0)
                .child(badges)
                .child(buttons)
                .child(folder_row)
                .child(controls),
        )
        .elevation(Elevation::Elevated)
        .padding(14.0)
        .occlude(true)
        .build(ctx)
    };

    let mut idle_hits = HitMap::new();
    renderer.draw(|frame| {
        idle_hits = render_with_input(
            frame,
            basis,
            area,
            build_panel(&light),
            FrameInput::default(),
        );
    });
    assert!(search_drawn.get());
    // 禁用态与常态隐藏的组悬停图标均不应暴露命中区。
    for hidden in [
        "btn-disabled",
        "check-disabled",
        "sw-off",
        "s-dec",
        "folder-close",
    ] {
        assert!(
            idle_hits.rect_of(&hidden).is_none(),
            "{hidden} should not register hit rect"
        );
    }
    for visible in [
        "btn-primary",
        "btn-secondary",
        "btn-ghost",
        "btn-danger",
        "folder-row",
        "check",
        "sw-on",
        "seg-a",
        "seg-b",
        "seg-c",
        "sel",
        "s-ed",
        "s-inc",
        "search-clear",
    ] {
        assert!(
            idle_hits.rect_of(&visible).is_some(),
            "{visible} should register hit rect"
        );
    }

    // 悬停 folder-row 时，IconButton 应自动显现并产生命中矩形；在键盘焦点态下绘制焦点环而不残留悬停。
    let row_rect = idle_hits.rect_of(&"folder-row").expect("folder row");
    let primary_rect = idle_hits.rect_of(&"btn-primary").expect("primary button");
    let mut pointer_hits = HitMap::new();
    renderer.invalidate();
    renderer.draw(|frame| {
        pointer_hits = render_with_input(
            frame,
            basis,
            area,
            build_panel(&light),
            FrameInput::pointer(Some((row_rect.x + 8.0, row_rect.y + 8.0)))
                .with_pressed(Some(&"btn-secondary")),
        );
    });
    assert!(pointer_hits.rect_of(&"folder-close").is_some());
    let mut hovered_rgba = Vec::new();
    renderer.image().unwrap().write_rgba(&mut hovered_rgba);

    let mut kbd_hits = HitMap::new();
    renderer.invalidate();
    renderer.draw(|frame| {
        kbd_hits = render_with_input(
            frame,
            basis,
            area,
            build_panel(&light),
            FrameInput::pointer(Some((primary_rect.x + 8.0, primary_rect.y + 8.0)))
                .with_focused(Some(&"btn-primary"))
                .with_modality(InputModality::Keyboard),
        );
    });
    assert!(kbd_hits.rect_of(&"folder-close").is_none());
    let mut kbd_rgba = Vec::new();
    renderer.image().unwrap().write_rgba(&mut kbd_rgba);
    assert_ne!(hovered_rgba, kbd_rgba);
}

#[test]
fn step_index_skips_disabled_items() {
    use dayleaf_cpui::headless::step_index;

    // 全部禁用时返回 None，跳过不可用项并校验闭环/钳位与翻页语义。
    assert_eq!(step_index(None, 1, 0, true, |_| false), None);
    assert_eq!(step_index(Some(0), 1, 3, true, |_| true), None);

    // 可用条目为 0, 2, 4。
    let step = |from, delta, wrap| step_index(from, delta, 5, wrap, |i| matches!(i, 1 | 3));
    assert_eq!(step(None, 1, true), Some(0));
    assert_eq!(step(Some(0), 1, true), Some(2));
    assert_eq!(step(Some(4), 1, true), Some(0));
    assert_eq!(step(Some(0), -1, true), Some(4));

    // 非闭环模式下到达边界停留在最后一个可用项。
    assert_eq!(step(Some(4), 1, false), Some(4));
    assert_eq!(step(Some(0), -1, false), Some(0));
    assert_eq!(step(Some(0), 2, false), Some(2));
    assert_eq!(step(Some(2), 10, false), Some(4));
}

#[test]
fn typeahead_cycles_single_letters_and_keeps_matching_prefixes() {
    use dayleaf_cpui::headless::find_typeahead_match;

    let items = ["Alpha", "Beta (disabled)", "Blue", "Banana", "Berry"];
    let find = |query: &str, from| {
        let matches = |i: usize, query: &str| items[i].to_lowercase().starts_with(query);
        find_typeahead_match(from, query, items.len(), matches, |i| i == 1)
    };
    assert_eq!(find("b", None), Some(2));
    assert_eq!(find("b", Some(2)), Some(3));
    assert_eq!(find("b", Some(4)), Some(2));
    assert_eq!(find("bl", Some(4)), Some(2));
    assert_eq!(find("bl", Some(2)), Some(2));
    assert_eq!(find("x", None), None);
}

#[test]
fn safe_polygon_protects_the_way_to_the_submenu() {
    use dayleaf_cpui::headless::SafePolygon;

    // SafePolygon：向右展开子菜单时斜向移动受保护，纯垂直向下移出保护区。
    let submenu = Rect::new(200.0, 80.0, 150.0, 120.0);
    let poly_right = SafePolygon::new((150.0, 100.0), submenu, 6.0);
    assert!(poly_right.contains((175.0, 125.0)));
    assert!(poly_right.contains((220.0, 130.0)));
    assert!(!poly_right.contains((150.0, 135.0)));
    assert!(!poly_right.contains((140.0, 105.0)));

    // 向左翻转展开的子菜单同样适用。
    let poly_left = SafePolygon::new((260.0, 100.0), Rect::new(80.0, 80.0, 140.0, 120.0), 6.0);
    assert!(poly_left.contains((235.0, 120.0)));
    assert!(!poly_left.contains((260.0, 135.0)));
}

#[test]
fn switch_builder_matches_paint_switch_with_translucent_track() {
    use dayleaf_cpui::Disableable;
    use dayleaf_cpui::widgets::paint_switch;

    let mut light = Theme::default_light();
    light.switch_off = Color::hex(0x000000).alpha(0.14);

    let mut dark = Theme::default_dark();
    dark.switch_off = Color::hex(0xFFFFFF).alpha(0.16);

    let track = Rect::new(13.0, 10.0, 34.0, 20.0);
    let pointer = (track.x + track.w * 0.5, track.y + track.h * 0.5);

    let cases = [
        ("off-idle", false, false, false, None),
        ("off-hover", false, false, true, None),
        ("on-disabled", true, true, false, None),
        ("mid-slide", true, false, false, Some(0.5)),
    ];

    for (theme_name, theme) in [("light", light), ("dark", dark)] {
        let mut renderer = Renderer::offscreen(60.0, 40.0, 1.0, theme.surface, None, None)
            .expect("offscreen renderer initializes");
        let metrics = renderer.metrics(FontKind::Ui, 13.0);
        let basis = TextBasis {
            ui_size: 13.0,
            x_height: metrics.x_height,
            cap_height: metrics.cap_height,
        };
        let ctx = UiCtx::new(&theme, basis, 13.0, 11.5);

        for (case_name, on, disabled, hovered, progress) in cases {
            let mut builder = Switch::new(on, ()).disabled(disabled);
            if let Some(p) = progress {
                builder = builder.progress(p);
            }
            let mut pending = Some(builder.build(ctx));
            let input = FrameInput::pointer(hovered.then_some(pointer));

            renderer.invalidate();
            renderer.draw(|frame| {
                if let Some(node) = pending.take() {
                    let _ = render_with_input(frame, basis, track, node, input);
                }
            });
            let mut builder_px = Vec::new();
            renderer.image().unwrap().write_rgba(&mut builder_px);

            let state = SwitchState {
                on,
                progress,
                hovered,
                enabled: !disabled,
            };
            renderer.invalidate();
            renderer.draw(|frame| {
                paint_switch(frame, &theme, track, state, Rect::new(0.0, 0.0, 60.0, 40.0));
            });
            let mut paint_px = Vec::new();
            renderer.image().unwrap().write_rgba(&mut paint_px);

            let max_diff = builder_px
                .iter()
                .zip(paint_px.iter())
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0);
            assert!(
                max_diff <= 10,
                "[{theme_name}/{case_name}] Switch Builder diverged from paint_switch (max_diff={max_diff})"
            );
            // Sample interior track pixel away from AA corners and knob to verify exact composited RGB.
            let sample_x = if on && progress.is_none() {
                (track.x + 6.0) as usize
            } else if progress.is_some() {
                (track.x + 5.0) as usize
            } else {
                (track.x + 28.0) as usize
            };
            let sample_y = (track.y + track.h * 0.5) as usize;
            let idx = (sample_y * 60 + sample_x) * 4;
            let interior_diff = (0..3)
                .map(|c| builder_px[idx + c].abs_diff(paint_px[idx + c]))
                .max()
                .unwrap_or(0);
            assert!(
                interior_diff <= 2,
                "[{theme_name}/{case_name}] interior track RGB diverged (interior_diff={interior_diff})"
            );
        }
    }
}

#[test]
fn stepper_non_editable_suppresses_center_hit_and_hover_while_buttons_remain_active() {
    let theme = test_theme();
    let mut renderer = Renderer::offscreen(180.0, 60.0, 1.0, theme.surface, None, None)
        .expect("offscreen renderer initializes");
    let metrics = renderer.metrics(FontKind::Ui, 13.0);
    let basis = TextBasis {
        ui_size: 13.0,
        x_height: metrics.x_height,
        cap_height: metrics.cap_height,
    };
    let ctx = UiCtx::new(&theme, basis, 13.0, 11.5);
    let rect = Rect::new(16.0, 16.0, 136.0, 28.0);
    let build = || {
        Stepper::new("100%", ("dec", "edit", "inc"))
            .editable(false)
            .build(ctx)
    };

    let mut idle_hits = HitMap::new();
    let mut idle_pending = Some(build());
    renderer.invalidate();
    renderer.draw(|frame| {
        if let Some(node) = idle_pending.take() {
            idle_hits = render_with_input(frame, basis, rect, node, FrameInput::pointer(None));
        }
    });
    let mut idle_px = Vec::new();
    renderer.image().unwrap().write_rgba(&mut idle_px);

    assert!(idle_hits.rect_of(&"dec").is_some());
    assert!(idle_hits.rect_of(&"inc").is_some());
    assert!(idle_hits.rect_of(&"edit").is_none());

    // Hovering center value cell does not highlight or hit.
    let center_pt = (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
    let mut center_hits = HitMap::new();
    let mut center_pending = Some(build());
    renderer.invalidate();
    renderer.draw(|frame| {
        if let Some(node) = center_pending.take() {
            center_hits = render_with_input(
                frame,
                basis,
                rect,
                node,
                FrameInput::pointer(Some(center_pt)),
            );
        }
    });
    let mut center_hover_px = Vec::new();
    renderer.image().unwrap().write_rgba(&mut center_hover_px);
    assert_eq!(center_hits.at(center_pt.0, center_pt.1), None);
    assert_eq!(idle_px, center_hover_px);

    // Hovering `+` step button both hits `"inc"` and visually highlights the button/glyph.
    let inc_rect = idle_hits.rect_of(&"inc").unwrap();
    let inc_pt = (inc_rect.x + inc_rect.w * 0.5, inc_rect.y + inc_rect.h * 0.5);
    let mut inc_hits = HitMap::new();
    let mut inc_pending = Some(build());
    renderer.invalidate();
    renderer.draw(|frame| {
        if let Some(node) = inc_pending.take() {
            inc_hits =
                render_with_input(frame, basis, rect, node, FrameInput::pointer(Some(inc_pt)));
        }
    });
    let mut inc_hover_px = Vec::new();
    renderer.image().unwrap().write_rgba(&mut inc_hover_px);
    assert_eq!(inc_hits.at(inc_pt.0, inc_pt.1), Some(&"inc"));
    assert_ne!(idle_px, inc_hover_px);
}
