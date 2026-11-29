# Graphify

When the user types `/graphify`, read and follow the installed skill at `~/.Codex/skills/graphify/SKILL.md` before doing anything else.

# Release after every prompt

Before finishing each user prompt in this project, commit and push the work and publish a new GitHub release with both Windows x64 executables. Apply this even if the prompt results in no code changes, unless the user explicitly asks to skip publishing.

1. Check the latest GitHub release and remote tags. Use the next unused patch version unless the user specifies a different version. Update the `molo-tracker` package version in `Cargo.toml` and `Cargo.lock`.
2. Run `cargo fmt --all -- --check` and `cargo test --locked`. Run `./installer/build.ps1` with the Windows x64 MSVC Rust toolchain and Inno Setup 6. It builds `target/release/molo-tracker.exe` and `target/installer/MoloTracker-Setup-<version>-x64.exe`.
3. Commit the intended changes and push to `origin/main`, or to the branch the user specifies. Create and publish GitHub release `v<version>` from that exact commit with both executables and release notes describing the changes.
4. Verify the remote branch, release tag, and uploaded files. Include the release and download links in the final response. If a build or verification fails, resolve it before publishing or report the blocker.
