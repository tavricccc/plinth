//! `keymap` 的测试：绑定表不冲突、留白胶囊写法、「快捷键」页分组与筛选，
//! 差异标签接手的命令清单，以及输入法接管的按键。

use super::*;

#[test]
fn no_two_bindings_fight_over_a_key() {
    let table = default_bindings();
    for (i, a) in table.iter().enumerate() {
        for b in &table[i + 1..] {
            let same_key = a.first == b.first && a.second == b.second;
            if !same_key || a.when.mask() & b.when.mask() == 0 {
                continue;
            }
            // 范围重叠时，前面那条的范围必须更小（优先匹配），且两者不能完全相同。
            let narrower = a.when.mask() & !b.when.mask() == 0 && a.when != b.when;
            assert!(
                narrower || a.action == b.action,
                "{} 同时是 {:?}（{:?}）和 {:?}（{:?}）",
                a.label(),
                a.action,
                a.when,
                b.action,
                b.when
            );
        }
        if a.second.is_some() {
            assert!(
                !table.iter().any(|b| b.first == a.first
                    && b.second.is_none()
                    && b.when.mask() & a.when.mask() != 0),
                "{} 的第一下自己也是命令",
                a.label()
            );
        }
    }
}

/// 按键的写法读入后再写出不变；写法不对时读不出来。
#[test]
fn key_specs_round_trip() {
    for b in default_bindings() {
        let text = binding_spec(b.first, b.second);
        assert_eq!(parse_spec(&text), Some((b.first, b.second)), "{text}");
    }
    let ctrl_plus = Stroke {
        key: KeyCode::Char('+'),
        mods: Mods::CTRL,
    };
    assert_eq!(parse_spec("Ctrl++"), Some((ctrl_plus, None)));
    assert_eq!(
        parse_spec("win+F4").map(|(s, _)| s),
        Some(Stroke {
            key: KeyCode::F(4),
            mods: Mods::META
        })
    );
    for bad in [
        "",
        "ctrl+",
        "ctrl+shift",
        "f13",
        "a b c",
        "ctrl+hyper+a",
        "numpad_x",
    ] {
        assert_eq!(parse_spec(bad), None, "{bad}");
    }
}

/// 改过的键整组替换默认键位，并从其他命令上拿走同一个键；配置中的写法读写一致。
#[test]
fn custom_keys_replace_the_default_and_take_the_key() {
    let mut map = std::collections::BTreeMap::new();
    map.insert("quickOpen".to_owned(), vec!["ctrl+o".to_owned()]);
    map.insert("markdownBold".to_owned(), vec![]);
    map.insert("noSuchCommand".to_owned(), vec!["ctrl+j".to_owned()]);
    map.insert(
        "save".to_owned(),
        vec!["ctrl+s".to_owned(), "ctrl+".to_owned()],
    );
    // 已移除的命令不算问题。
    let retired = [
        "toggleTerminal",
        "recentFiles",
        "deleteAllLeft",
        "joinLines",
        "expandSelection",
        "shrinkSelection",
        "jumpToBracket",
        "foldRecursively",
        "unfoldRecursively",
        "foldLevel1",
        "foldLevel7",
        "highlightWord",
        "clearWordHighlights",
        "copyAbsoluteReference",
        "nextTab",
        "previousTab",
        "closeOtherTabs",
        "closeAllTabs",
        "moveTabToWindow",
        "moveToSplitRight",
        "moveToSplitDown",
        "copyKeyPath",
        "focusSidebar",
        "installShellCommand",
        "uninstallShellCommand",
    ];
    for id in retired {
        assert_eq!(Action::from_id(id), None, "{id}");
        map.insert(id.to_owned(), vec!["ctrl+j".to_owned()]);
    }
    let (custom, problems) = Custom::from_config(&map);
    assert_eq!(problems.len(), 2, "{problems:?}");
    let table = custom.apply();
    let keys = |action| {
        (table.iter())
            .filter(|b| b.action == action)
            .map(|b| b.label())
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(Action::QuickOpen), ["Ctrl+O"]);
    assert!(keys(Action::OpenFile).is_empty());
    assert!(keys(Action::MarkdownBold).is_empty());
    assert_eq!(keys(Action::Save), ["Ctrl+S"]);
    let mut written = map.clone();
    written.remove("noSuchCommand");
    written.retain(|id, _| !retired.contains(&id.as_str()));
    written.insert("save".to_owned(), vec!["ctrl+s".to_owned()]);
    assert_eq!(custom.to_config(), written);

    // Ctrl+D 改给「斜体」后，「向下复制行」或新冲突方按优先级只保留一个命令。
    let mut custom = Custom::default();
    let ctrl_d = parse_spec("ctrl+d").unwrap();
    custom.set(Action::MarkdownItalic, vec![ctrl_d]);
    let table = custom.apply();
    let found = lookup(&table, ctrl_d.0, None, Context::Markdown);
    assert_eq!(found, Lookup::Run(vec![Action::MarkdownItalic]));
    // 两个改过的命令抢同一个键时，只有一个命令得到它；去掉其中一个后另一个得到。
    custom.set(Action::MarkdownBold, vec![ctrl_d]);
    let table = custom.apply();
    let Lookup::Run(found) = lookup(&table, ctrl_d.0, None, Context::Markdown) else {
        panic!("Ctrl+D 应有命令");
    };
    assert_eq!(found.len(), 1);
    custom.release(found[0], ctrl_d);
    let table = custom.apply();
    let other = lookup(&table, ctrl_d.0, None, Context::Markdown);
    assert!(matches!(other, Lookup::Run(ref a) if a.len() == 1 && a[0] != found[0]));
    custom.reset(Action::MarkdownBold);
    custom.reset(Action::MarkdownItalic);
    assert!(custom.is_empty());
    for (i, action) in ACTIONS.iter().enumerate() {
        assert_eq!(Action::from_id(&action.id()), Some(*action));
        assert!(!ACTIONS[i + 1..].iter().any(|a| a.id() == action.id()));
    }
}
