# crumbkit-signal

crumbkit-signal tells whether the process ignores a signal, such as SIGHUP
in a tool started with nohup. It reads the signal's disposition and changes
nothing. A tool asks before it installs a handler, so it can leave alone a
signal that it started with ignored. The crate holds crumbkit's only unsafe
code, one read-only `sigaction` call ([ADR-0273]). It does nothing on
Windows.

## Adding it

```toml
[target.'cfg(unix)'.dependencies]
crumbkit-signal = "0.6"
```

## Example

[`is_ignored`] takes the signal's number, which is 1 for SIGHUP:

```rust
#[cfg(unix)]
if crumbkit_signal::is_ignored(1) {
    // The tool started with SIGHUP ignored, so it installs no handler.
}
```

[ADR-0273]: https://github.com/crumbkit/crumbkit/blob/main/docs/decisions/project/lints/0273-one-crate-holds-crumbkits-unsafe-code.md
