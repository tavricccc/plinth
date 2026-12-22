//! 单实例转交的测试：消息编解码与版本兼容、套接字路径、规范路径与目录权限。

use super::*;

fn target(path: &str, line: Option<usize>, col: Option<usize>) -> Target {
    Target {
        path: PathBuf::from(path),
        line,
        col,
    }
}

#[test]
fn messages_round_trip() {
    let targets = vec![
        target("/p/a b.rs", Some(9), Some(2)),
        target("/p/中文:名字.txt", None, None),
        target("/p", None, None),
    ];
    let launch = |targets: &[Target], token: Option<&str>| Launch {
        targets: targets.to_vec(),
        token: token.map(str::to_owned),
    };
    assert_eq!(
        decode(&encode(&targets, None)),
        Some(launch(&targets, None))
    );
    assert_eq!(decode(&encode(&[], None)), Some(Launch::default()));
    let token = "plinth-1234_TIME5678";
    assert_eq!(
        decode(&encode(&targets, Some(token))),
        Some(launch(&targets, Some(token)))
    );
    assert_eq!(
        decode(&encode(&[], Some(token))),
        Some(launch(&[], Some(token)))
    );
    // 没有令牌时发第 1 版消息，较早版本的 plinth 也能收下。
    assert!(encode(&targets, None).starts_with(HELLO.as_bytes()));
    // 不合法的令牌不写入消息。
    for bad in ["", "a\nb", "a\0b"] {
        assert_eq!(
            encode(&targets, Some(bad)),
            encode(&targets, None),
            "{bad:?}"
        );
    }
    assert_eq!(decode(b"plinth-open 2\n"), None);
    assert_eq!(decode(b"plinth-open 2\ntoken"), None);
    assert_eq!(decode(b"plinth-open 1\n/p\0x\0\0"), None);
    assert_eq!(decode(b"plinth-open 3\n"), None);
}

/// 回归：消息不限长度时会全部读进内存；管道上的长度前缀超过上限时不读消息，也不交给界面线程。
#[test]
fn oversized_pipe_messages_are_dropped() {
    let message = encode(&[target(r"C:\p", None, None)], None);
    let framed = |length: u64| {
        let mut bytes = length.to_le_bytes().to_vec();
        bytes.extend_from_slice(&message);
        std::io::Cursor::new(bytes)
    };
    let read = |mut bytes| imp::read_message(&mut bytes);
    assert_eq!(read(framed(message.len() as u64)).unwrap().targets.len(), 1);
    assert_eq!(read(framed(imp::MESSAGE_LIMIT + 1)), None);
    assert_eq!(read(framed(message.len() as u64 + 1)), None, "读不全");
}
