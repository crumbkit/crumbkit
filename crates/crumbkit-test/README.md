# crumbkit-test

Fast, zero-ceremony checks for clap and crumbkit command-line tools.

```rust,no_run
use clap::Command;
use crumbkit::Tool;

let cmd = Command::new("mytool");
let tool = Tool::new();

// Fast in-process checks (no golden files, no binary spawning):
crumbkit_test::check_cli(&cmd, &tool);

// Check that every command invocation in SKILL.md parses against clap:
crumbkit_test::check_skill(&cmd, "```sh\nmytool --help\n```");
```

For CLIs with external JSON contract consumers, opt into schema compatibility
checking with `crumbkit_test::check_released_shapes`.
