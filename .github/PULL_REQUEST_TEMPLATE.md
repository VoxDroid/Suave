## What and why

<!-- What does this change, and why? Link the issue: Closes #123 -->

## How it was tested

- [ ] `cargo fmt --check` is clean, and there are no warnings with and without `--features tour`
- [ ] `cargo test --features tour` passes
- [ ] The tour rounds that show the change pass, and I looked at their pictures
- [ ] Tried by hand on Windows 11

## Checklist

- [ ] Nothing runs, wakes up or is painted because of this while nobody uses it
- [ ] The taskbar of Windows still comes back after leaving, removing and a crash (for changes to `os/taskbar.rs`, `os/tray.rs`, `os/edge.rs`, `setup.rs`)
- [ ] The code is my own, or its licence allows it under the GPL-3.0 and it says where it is from
- [ ] Pictures of before and after for visible changes, with nothing private in them
- [ ] `CHANGELOG.md` and the pages in `docs/` say what is new, where somebody would look for it
