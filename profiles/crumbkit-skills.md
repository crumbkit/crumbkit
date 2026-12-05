# crumbkit-skills

A program adopts this profile when its workspace depends on
`crumbkit-skills`, which embeds the program's agent skill in the binary.

## test

| ID | Group | Rule | Check |
| --- | --- | --- | --- |
| KIT-SKILL-1 | `interface` | The program embeds its skill with crumbkit-skills and mounts `skills install`, `skills check` and `skills print`. | `<tool> skills print` prints the skill, and `<tool> skills check` exits with a code other than 0 when an installed copy is missing or differs |
| KIT-SKILL-2 | `testing` | Every command line in the embedded skill names a command and flags that the program has. | `cargo crumbkit tool-skill check --bin <name>` in CI |

## Reasons

- KIT-SKILL-1: An agent learns the program from its skill, and a skill
  embedded in the binary always matches the binary's version.
- KIT-SKILL-2: A skill that names a removed command or flag teaches an agent
  a command line that fails.
