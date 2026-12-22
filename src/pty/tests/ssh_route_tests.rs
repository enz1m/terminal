//! SSH destinations.

use super::*;

/// The user-controlled destination must be positional after a literal `--` in
/// BOTH the sshpass and direct branches, so `-oProxyCommand=…` cannot be
/// parsed as an option that runs a local command.
///
/// Sabotage: delete the `c.arg("--")` in either branch → that branch's
/// fixture reddens (no `--` found / destination not isolated).
#[test]
fn ssh_2511_destination_is_isolated_after_double_dash() {
    let host = ssh_2511_host("-oProxyCommand=printf PWN", "");

    let ssh_bin = ssh_2511_stub_executable("dd-ssh");
    let sshpass_bin = ssh_2511_stub_executable("dd-sshpass");

    // sshpass branch (password present, both helpers resolvable).
    let (sshpass_cmd, _secret) = build_ssh_command_with(
        &host,
        Some("pw"),
        ssh_2511_resolver(vec![("ssh", ssh_bin.clone()), ("sshpass", sshpass_bin)]),
    )
    .expect("build sshpass ssh command");
    assert_double_dash_isolates_destination(&sshpass_cmd, &host.destination);

    // direct branch (no password).
    let (direct_cmd, _none) =
        build_ssh_command_with(&host, None, ssh_2511_resolver(vec![("ssh", ssh_bin)]))
            .expect("build direct ssh command");
    assert_double_dash_isolates_destination(&direct_cmd, &host.destination);
}
