//! Spawn configuration.

use super::*;

#[test]
fn remote_prompt_command_quoting_preserves_embedded_single_quotes() {
    assert_eq!(shell_single_quote("printf 'x'"), "'printf '\\''x'\\'''");
    let assignment = format!("PROMPT_COMMAND={}", shell_single_quote(BASH_PROMPT_COMMAND));
    assert!(assignment.contains("'\\''\\033]133;D;%d"));
}
