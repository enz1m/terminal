//! SSH confirmations.

use super::*;

/// Both branches force one confirming host-key policy, so an unknown or
/// changed key ends the launch until the user accepts that exact fingerprint.
/// A weaker value anywhere in argv would let an sshpass-delivered secret reach
/// an unverified host.
#[test]
fn ssh_host_key_confirmation_is_forced_in_both_branches() {
    let host = ssh_2511_host("h", "");
    let ssh_bin = ssh_2511_stub_executable("hostkey-ssh");
    let sshpass_bin = ssh_2511_stub_executable("hostkey-sshpass");

    let (via_pass, _secret) = build_ssh_command_with(
        &host,
        Some("pw"),
        ssh_2511_resolver(vec![("ssh", ssh_bin.clone()), ("sshpass", sshpass_bin)]),
    )
    .expect("build sshpass command");
    let (direct, _none) =
        build_ssh_command_with(&host, None, ssh_2511_resolver(vec![("ssh", ssh_bin)]))
            .expect("build direct command");

    for (branch, cmd) in [("sshpass", &via_pass), ("direct", &direct)] {
        let argv = argv_strings(cmd);
        let boundary = argv
            .iter()
            .position(|arg| arg == "--")
            .unwrap_or_else(|| panic!("{branch} argv must contain a literal `--`; argv={argv:?}"));
        let policies: Vec<&str> = argv[..boundary]
            .windows(2)
            .filter(|pair| pair[0] == "-o" && pair[1].starts_with("StrictHostKeyChecking="))
            .map(|pair| pair[1].as_str())
            .collect();
        assert_eq!(
            policies,
            ["StrictHostKeyChecking=ask"],
            "{branch} branch must pass exactly one confirming host-key policy; argv={argv:?}"
        );
        for arg in &argv {
            assert!(
                !arg.starts_with("StrictHostKeyChecking=")
                    || arg.as_str() == "StrictHostKeyChecking=ask",
                "{branch} branch admits an unconfirmed host key: {arg:?}"
            );
        }
    }
}
