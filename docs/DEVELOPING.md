# Developing lloyd

## Command-line options

Mostly for automated testing and benchmarking.

```sh
lloyd --screenshot out.png    # draw ~120 frames, save the window, exit
lloyd --self-test out.json    # drive the editor with scripted input, exit
lloyd place.rbxl --bench out.json [--play] [--seconds 10]   # frame times (avg, 1% low, slowest frames)
lloyd --stats place.rbxl      # what's in a place (counts by class)
lloyd --camera X,Y,Z,YAW,PITCH ...   # start the camera somewhere (degrees)
# Play a place and look at it like Studio's 863×675 view: click at 40 s, run
# Luau on the client at 45 s, screenshot (plus FILE.view.png) and Output at 50 s
lloyd place.rbxl --play --window 1148x1072 --click 110,143@40 \
  --luau client probe.luau@45 --screenshot shot.png --shot-after 50 --log out.txt
# Several shots timed from the start of Play: shot-2s.png, shot-10s.png, ...
# (each with .view.png, the viewport alone) and shot.frames.json (frame times)
lloyd place.rbxl --play --from-play --shots 2,5,10,20,40 --screenshot shot.png
# A fractional time keeps its decimals (--shots 2.5 -> shot-2.5s.png, 6 or 6.0
# -> shot-6s.png); every file written is printed as "[shot] /abs/path.png" on
# stdout and at the end of the --log file.
# Click a TextBox, type into it, press Enter; turn the wheel at a view position
# (over a ScrollingFrame) instead of the centre:
lloyd place.rbxl --play --from-play --shots 5 --screenshot t.png \
  --click 120,95@2 --type "hello"@2.5 --key Enter@3 --wheel -3@4:400,250
lloyd --write-corpus tools/fidelity/corpus   # regenerate the demo / control places
cargo test --workspace           # unit tests (undo/redo, files, Luau runtime, physics, meshes, FBX, GUI, PKCE)
```
`LLOYD_GUI_DEBUG=1` logs GUI clicks and remote calls to Output;
`LLOYD_NO_GUI=1` hides every GUI (to tell GUI from 3D in a picture).

The `--bench` report (round 20) has, besides avg / 1%-low fps and the
section timers per frame (`play_tick`, `p6b_lua`, `gui_walk`, `gui_mesh`,
`ray_parts`, … and `between_frames`, the time outside the frame's own work),
`lua`: the slowest Lua by connection ("Chunk:line Event"), by resumed
thread ("(resume) Chunk:line" where it waits) and by script start, and
`api`: the slowest engine members called from Lua ("call
FindPartOnRayWithIgnoreList", "index Position") with their call counts.
`LLOYD_HITCH=1` prints every Lua resume over 10 ms (with the engine
calls inside one over 300 ms) and every engine call over 5 ms, to find
hitches.

On macOS there is no gamescope: `--screenshot`, `--self-test` and `--bench`
open a normal window (keep it in front; macOS slows down hidden windows).
On Linux, `--screenshot`, `--self-test` and `--bench` run inside a headless gamescope,
so they never open a window on your screen (`LLOYD_VISIBLE_TESTS=1` shows
them). gamescope's own lines (and its Xwayland's and Vulkan WSI layer's) stay
out of the console: lloyd's stdout / stderr come through, gamescope's are
shown only when the run fails. The self-test's last step opens your place
(set `LLOYD_PERF_PLACE` to a local place file) read-only,
plays it for 5 s and records the average and 1%-low frame times.

## Which crate do I edit?

| Package | Edit here for |
|---|---|
| `lloyd` (root) | Studio UI, editing tools, plugins, and project workflows |
| `lloyd-core` | Documents, undo, file I/O, math, assets, meshes, and terrain data |
| `lloyd-physics` | Rigid bodies, collisions, queries, and humanoid physics |
| `lloyd-render` | Rendering, shaders, lighting, skinning, and world-space GUIs |
| `lloyd-engine` | Luau APIs, simulation, replication, GUIs, avatar, and audio |
| `lloyd-player` | Play and Run, game input, the game menu, and the standalone window |
| `lloyd-net` | Team Create connections and live synchronization |
| `lloyd-account` | Sign-in, avatars, asset access, and publishing |

Build the standalone player with `cargo build -p lloyd-player`.
Use `cargo check --workspace --all-targets` and `cargo test --workspace` to check the full workspace.

## Source paths

| Path | What it does |
|---|---|
| `crates/lloyd-core/src/doc.rs` | the document: DOM, undo/redo, copy/paste, group, file I/O |
| `crates/lloyd-render/src/render.rs`, `crates/lloyd-render/src/shader.wgsl` | wgpu renderer (offscreen MSAA texture shown in egui) |
| `crates/lloyd-render/src/scene.rs` | turns parts and Lighting into draw data |
| `src/viewport.rs` | camera input, picking, selection boxes, gizmos |
| `src/explorer.rs`, `src/properties.rs` | the Explorer and Properties panels |
| `src/app.rs` | menus, toolbar, shortcuts, docking, screenshot harness |
| `src/account_ui.rs` | the account window (background threads) |
| `src/selftest.rs` | `--self-test` scripted input driver |
| `crates/lloyd-engine/src/runtime.rs`, `crates/lloyd-engine/src/ltypes.rs` | Luau runtime: Instance API, signals, scheduler; Roblox datatypes |
| `crates/lloyd-player/src/play.rs`, `crates/lloyd-physics/src/physics.rs` | Play / Run / Stop, character, rapier3d physics; `physics::move_humanoid` is Studio's Humanoid controller (floor rays, hip spring, body box; docs/MECHANICS.md "Round 22") |
| `src/script_editor.rs` | script tabs: highlighting, line numbers, syntax check |
| `crates/lloyd-engine/src/replicate.rs` | server → client copy and per-frame replication |
| `crates/lloyd-engine/src/rig.rs`, `crates/lloyd-engine/src/avatar.rs` | R15 / R6 rigs, posing from Motor6D.Transform, states; avatar loading and dressing |
| `crates/lloyd-core/src/default_scripts.rs` | Roblox's default player / character scripts, read from the Studio install at Play |
| `crates/lloyd-core/src/mesh.rs`, `crates/lloyd-core/src/texture.rs`, `crates/lloyd-core/src/assets.rs` | mesh parsing (Roblox mesh 1–7, OBJ), PNG/JPEG/DDS, asset download and cache, clothing |
| `crates/lloyd-engine/src/runtime_ext.rs`, `crates/lloyd-engine/src/library.luau` | engine members beyond the core API (ClickDetector, Sound, Mouse, tags, raycasts…) and services written in Luau (TweenService, Debris, DataStores…) |
| `crates/lloyd-player/src/play_game.rs` | in-game interaction in Play: clicks, chat, tools and hotbar, explosions, sounds, NPC MoveTo |
| `crates/lloyd-core/src/terrain.rs`, `crates/lloyd-engine/src/audio.rs` | voxel terrain (SmoothGrid) decoding and meshing; sound playback (rodio) |
| `crates/lloyd-core/src/bench.rs` | frame-time measurement and the section timers |
| `crates/lloyd-engine/src/gui.rs`, `crates/lloyd-engine/src/gui_walk.rs`, `crates/lloyd-engine/src/gui_input.rs` | GUIs: fonts, images, rich text; layout and drawing of one GUI; placing GUIs on screen / surfaces / billboards and the mouse and keyboard |
| `crates/lloyd-core/src/fbx.rs` | binary FBX reader and the Roblox-style import for `LoadAsset` |
| `crates/lloyd-account` | the Roblox session (cookie, keyring, CSRF), profile and avatar, experiences, downloads, publishing |
| `src/lib.rs`, `src/main.rs` | the studio crate is a library with two front ends: the desktop binary (`run`) and the Android activity (`android::run`) |
| `src/android/`, `crates/lloyd-android`, `crates/lloyd-core/src/android_dirs.rs` | the Android app: logcat, APK assets, JNI (Vibrator, orientation, insets, connectivity, content URIs, clipboard, browser, storage permission), sensors, the file picker, the system clipboard, the activity's end and the Back button (`lifecycle.rs`); the cdylib `NativeActivity` loads and its `manifest.yaml`; the app's folders, which core's `paths.rs` reads — see docs/ANDROID.md |
| `crates/lloyd-engine/src/touch_input.rs`, `crates/lloyd-player/src/touch_gestures.rs`, `crates/lloyd-engine/src/device_sensors.rs` | fingers → scroll / tap / hold-to-drag / camera look, the Play movement stick and jump button; the game's touch gestures; the motion sensors behind UserInputService (platform-neutral; the tests run on the desktop) |
| `src/graphics_settings.rs` | View > GPU Driver: the adapter, backend and driver the 3D view runs on, weak-GPU mode, and on Android the Mesa (Turnip / PanVK) driver switch |

