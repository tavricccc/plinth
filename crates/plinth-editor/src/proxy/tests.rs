//! `proxy` 的测试：系统代理设置的解析、换成环境变量、例外列表，以及不覆盖已有的代理变量。

use super::*;

#[test]
fn the_windows_registry_settings_are_read_in_both_forms() {
    let one = "
HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings
    ProxyEnable    REG_DWORD    0x1
    ProxyServer    REG_SZ    127.0.0.1:7890
    ProxyOverride    REG_SZ    localhost;*.corp.example;*.local;10.*;169.254/16;<local>
";
    let proxy = parse_registry(one);
    assert_eq!(proxy.http.as_deref(), Some("127.0.0.1:7890"));
    assert_eq!(proxy.https.as_deref(), Some("127.0.0.1:7890"));
    let vars = proxy.vars();
    // 通配符去掉成为后缀；地址前缀和不完整的网段补成完整的网段。
    assert_eq!(
        vars[2],
        (
            "no_proxy",
            "localhost,.corp.example,.local,10.0.0.0/8,169.254.0.0/16".to_owned()
        )
    );

    let each = one.replace("127.0.0.1:7890", "http=a:1;https=b:2;socks=c:3");
    let proxy = parse_registry(&each);
    assert_eq!(proxy.http.as_deref(), Some("a:1"));
    assert_eq!(proxy.https.as_deref(), Some("b:2"));
    assert_eq!(proxy.socks.as_deref(), Some("c:3"));

    // 关着时地址还留在注册表里，不能用。
    let off = one.replace("0x1", "0x0");
    assert!(parse_registry(&off).vars().is_empty());
}

#[test]
fn a_proxy_already_in_the_environment_is_left_alone() {
    let mut command = Command::new("git");
    command.env("HTTPS_PROXY", "http://mine:1");
    apply(&mut command);
    let vars: Vec<_> = command.get_envs().collect();
    assert_eq!(vars.len(), 1, "{vars:?}");

    // 本进程继承来的也算，带着认证的代理不被系统的覆盖。
    let mut command = Command::new("curl");
    let inherited = |var: &str| (var == "HTTPS_PROXY").then(|| "http://u:p@corp:8080".into());
    apply_with(&mut command, inherited);
    assert_eq!(command.get_envs().count(), 0);

    // 关掉跟随以后什么都不设。
    set_proxy_mode(ProxyMode::Direct);
    let mut command = Command::new("git");
    apply(&mut command);
    assert_eq!(command.get_envs().count(), 0);
    set_proxy_mode(ProxyMode::System);
}
