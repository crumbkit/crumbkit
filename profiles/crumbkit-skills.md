# crumbkit-skills

A program adopts this profile when it names `crumbkit-skills` in the
`[dependencies]` or `[build-dependencies]` of a package in its workspace.
crumbkit-skills embeds the program's agent skill in the binary.

## test

| ID | Group | Rule | Check |
| --- | --- | --- | --- |
| KIT-SKILL-1 | `testing` | Every command line in the embedded skill names a command and flags that the program has. | `cargo crumbkit tool-skill check --bin <name>` in CI |

## Reasons

- KIT-SKILL-1: A skill that names a removed command or flag teaches an agent
  a command line that fails.
