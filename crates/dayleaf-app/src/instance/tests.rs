//! 单实例转交的测试：消息编解码和命名管道上的消息长度限制。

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
    assert_eq!(
        decode(&encode(&targets)),
        Some(Launch {
            targets: targets.clone()
        })
    );
    assert_eq!(decode(&encode(&[])), Some(Launch::default()));
    assert_eq!(decode(b"dayleaf-open 1\n/p\0x\0\0"), None);
    assert_eq!(decode(b"dayleaf-open 3\n"), None);
}

/// 回归：消息不限长度时会全部读进内存；管道上的长度前缀超过上限时不读消息，也不交给界面线程。
#[test]
fn oversized_pipe_messages_are_dropped() {
    use std::io::{Read, Write};

    let pipe = PathBuf::from(format!(
        r"\\.\pipe\dayleaf-test-{}-size",
        std::process::id()
    ));
    let (opened, launches) = std::sync::mpsc::channel();
    let _listener = Listener::bind_at(pipe.clone(), move |launch, answer| {
        let _ = opened.send(launch);
        let _ = answer.send(true);
    })
    .unwrap();
    let message = encode(&[target(r"C:\p", None, None)]);
    // 写出长度前缀和消息，返回对方的答复；没有收下时对方直接断开，没有答复。
    let send = |length: u64| {
        let mut stream = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&pipe)
            .unwrap();
        stream.write_all(&length.to_le_bytes()).unwrap();
        // 对方看到过长的前缀就断开，此时写入可能失败。
        let _ = stream.write_all(&message);
        let mut reply = String::new();
        let _ = stream.read_to_string(&mut reply);
        reply
    };
    assert_eq!(send(message.len() as u64), "ok\n");
    assert_eq!(launches.recv().unwrap().targets.len(), 1);
    assert_eq!(send(imp::MESSAGE_LIMIT + 1), "");
    assert_eq!(send(message.len() as u64 + 1), "", "读不全");
    assert!(launches.try_recv().is_err());
}
