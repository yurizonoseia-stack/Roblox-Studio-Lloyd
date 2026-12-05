# Lloyd Studio iOS packaging (experimental)

The workflow in `.github/workflows/ios-sim.yml` attempts two builds:

- `aarch64-apple-ios-sim` -> `Lloyd-Studio-iOS-Simulator.zip` containing `LloydStudio.app`
- `aarch64-apple-ios` -> `Lloyd-Studio-iOS-Unsigned.ipa` (not installable on a physical iPhone until signed/provisioned)

This is a packaging/bootstrap change, not a completed iOS port. The existing application has desktop `rfd` file-dialog call sites in `src/file_dialog.rs`, `src/crash_dialog.rs`, `src/studio_tools_panels.rs`, `crates/lloyd-profiler-ui/src/dialogs.rs`, and `src/android/crash_export.rs`. Those need an iOS document-picker implementation before `rfd` can safely be removed from iOS dependency resolution. UIKit safe-area propagation is also not yet wired to `egui::RawInput::safe_area_insets`; the engine already has a safe-area inset API, but this archive does not claim it is connected to iOS.

The workflow is intentionally build-first: it stops if Rust cannot compile the selected target rather than uploading a fake `.app`/`.ipa`. The Simulator bundle uses the project's 1024px PNG as a bundled icon image; a proper compiled iOS asset catalog (`Assets.car`) should be added for production distribution.

Android workflow and Android crate sources are left unchanged. The Android `cargo test --locked` path is not modified by this iOS bootstrap.
