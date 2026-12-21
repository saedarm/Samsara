# samsara build and usage guide

samsara takes any image and rearranges its pixels until they form your face. It never adds new colors. It only moves the pixels that are already in the image, then animates each one flying to its new spot. It is a fork of [obamify](https://github.com/Spu7Nix/obamify) by Spu7Nix, with Obama swapped out for whoever's photo you put in.

This guide covers:

1. [Install the tools](#1-install-the-tools)
2. [Put your face in it](#2-put-your-face-in-it)
3. [Rebuild the built-in presets](#3-rebuild-the-built-in-presets)
4. [Run the desktop app](#4-run-the-desktop-app)
5. [Use the app](#5-use-the-app)
6. [Build the web version](#6-build-the-web-version)
7. [Ship a release](#7-ship-a-release)
8. [Troubleshooting](#8-troubleshooting)
9. [How it works (the short version)](#9-how-it-works-the-short-version)

---

## 1. Install the tools

### Rust

Install Rust from <https://rustup.rs>. The repo has a `rust-toolchain` file, so the first `cargo` command you run inside the repo downloads the right version (1.85) and the WebAssembly target on its own. You don't pick a version yourself.

Check that it worked:

```
cargo --version
```

### Windows

rustup will ask you to install the **Visual Studio C++ Build Tools** if you don't already have them. Say yes, and make sure "Desktop development with C++" is checked. Nothing else is needed.

### macOS

Run `xcode-select --install` once if you've never built native code on this Mac.

### Linux

You need the usual windowing headers:

```
sudo apt install libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgtk-3-dev
```

### Clone

```
git clone https://github.com/saedarm/samify
cd samify
```

Run every command in this guide from the repo root, which is the folder with `Cargo.toml` in it.

---

## 2. Put your face in it

The "built-in target" is the face every image turns into. It lives in two files that get compiled into the program:

| File | What it is |
|---|---|
| `src/app/calculate/target256.png` | The face, 256×256. |
| `src/app/calculate/weights256.png` | A grayscale mask, 256×256. White areas must match the face closely; black areas barely matter. This is how the algorithm knows to spend its effort on your eyes and mouth instead of the wall behind you. |

You don't have to make these by hand. Run:

```
cargo run --release -- --set-target path/to/your-photo.jpg
```

Windows example:

```
cargo run --release -- --set-target C:\Users\Sam\Pictures\headshot.jpg
```

This command:

- crops the photo to a square from the center,
- resizes it to 256×256 and saves it as `target256.png`, and
- writes a matching `weights256.png` mask. The mask is a soft white oval over where a centered head would be, with a dimmer band at the bottom for the neck and shoulders.

The first run compiles the whole project, which takes about 5 minutes. After that it takes seconds.

The `--` in the command matters. Everything before it goes to cargo, and everything after it goes to samsara.

### Picking a good photo

The result is only as good as the photo. What works best:

- **Face the camera straight on**, with your head roughly centered. The crop is taken from the center, so an off-center face gets cut off.
- **Your head should fill about 60–70% of the frame.** Shoulders at the bottom edge is ideal. The original Obama photo is a good reference: head and top of shoulders, nothing else.
- **A plain background, even lighting and high contrast.** Strong darks (hair, eyes, eyebrows) and strong lights (teeth, forehead) give the algorithm features to aim for. A flat, washed-out photo comes out as mush.
- **Smiling helps.** Teeth are one of the most recognizable bright spots, and that's half of why the Obama version reads so well.
- **No sunglasses or hats.**

If your photo isn't square, crop it yourself first so your face sits where you want it. Paint, Photos or anything similar works.

### Mask options

The default oval works for a normal centered headshot. You have two other options.

**Flat mask.** Every pixel counts equally. Use this if your photo isn't a centered headshot, for example a full-body shot, or if you're turning images into something that isn't a face.

```
cargo run --release -- --set-target me.jpg --flat
```

**Hand-painted mask.** This gives the best results. Open `src/app/calculate/weights256.png` in any image editor. Paint your head and face white, the background black and the shoulders mid-gray, then blur it a little so the edges are soft. Save it as a PNG at the same 256×256 size. Open `target256.png` as a layer underneath so you can trace it. Doing this after `--set-target` means you start from its oval instead of a blank canvas.

### Did it work?

Open `src/app/calculate/target256.png`. It should be your face. You'll see the face in the app after the next two steps.

---

## 3. Rebuild the built-in presets

The app ships with five presets that play the moment it opens: `wisetree`, `blackhole`, `cat`, `cat2` and `colorful`. Each one lives in a folder under `presets/`:

```
presets/cat/
├── source.png         the starting image (the cat)
├── assignments.json   which source pixel goes to which spot in the face
├── target.png         copy of the face it was solved against (for reference)
└── output.png         what the finished face looks like (for reference)
```

`assignments.json` is the important one, and it was solved against Obama. Until you re-solve it, the cat still turns into Obama even after you change the target. Re-solve every preset with:

```
cargo run --release -- --bake-presets
```

Example output:

```
baking blackhole...
  0%
  10%
  ...
  done -> presets/blackhole
baking cat...
...
all presets baked. rebuild (cargo run --release) so the new files are embedded.
```

Each preset takes about 5 seconds. The command recompiles the program first, because the target image is compiled in. Then it overwrites all four files in each folder.

Look at any `presets/*/output.png` afterwards. It should be your face made out of cat pixels (or black hole pixels, and so on).

### Adding your own preset

1. Make a folder, for example `presets/dog/`, and put a square-ish `source.png` in it.
2. Run `cargo run --release -- --bake-presets`.
3. Add the folder name to the list at the very bottom of `src/app.rs`:

   ```rust
   include_presets! { "wisetree", "blackhole", "cat", "cat2", "colorful", "dog" }
   ```

4. Rebuild.

### Removing a preset

Delete its folder and take its name out of that same list. Keep at least one preset, because the app picks one at random on startup.

---

## 4. Run the desktop app

```
cargo run --release
```

A window opens and a random preset starts morphing into your face.

**Always use `--release`.** A debug build works but runs far slower, since the solver does a lot of math.

The program is now also a normal executable at:

- Windows: `target\release\samsara.exe`
- macOS/Linux: `target/release/samsara`

You can copy that one file anywhere and double-click it. Everything (the face, the presets and the icons) is compiled in, so it doesn't need the repo next to it.

---

## 5. Use the app

### The toolbar (top of the window)

| Control | What it does |
|---|---|
| **Preset list** | Switch between the built-in presets and any you've made. The small **x** next to a preset deletes it; it only appears once you have more than five presets. |
| **play transformation** | Replays the morph from the start. |
| **reverse** checkbox | Plays it backwards, so your face breaks apart into the original image. |
| **save gif** / **save reverse gif** | Records the current animation to a GIF. The files are named `samsara_<name>.gif` and `samsara_reverse_<name>.gif`. |
| **reincarnate new image** | Turns your own image into your face. This button glows until you've used it once. |
| **✏ (drawing mode)** | Draw something yourself and watch it turn into your face live. Desktop only. |

### Turning a new image into your face

1. Click **reincarnate new image** and pick a file (PNG, JPEG or WebP).
2. The **reincarnation settings** window opens. On the left is your image (the **source**) and on the right is your face (the **target**). Between them is an **overlap preview** that shows both on top of each other.
3. **Line them up.** Each side has **zoom**, **x-off.** and **y-off.** controls for choosing the square crop. If your source is also a face, zoom and shift it until its eyes sit on top of your eyes in the overlap preview. This makes the biggest difference to how good the result looks.
4. Optionally open **advanced settings**:

   | Setting | Range | What it does |
   |---|---|---|
   | **resolution** | 64–256 (default 128) | How many cells per side. The image is split into resolution × resolution cells, and each cell moves as one piece. Higher means more detail but slower: 256 has 4× as many cells as 128. |
   | **proximity importance** | default 13 | How much pixels prefer to stay near where they started. Higher means a more subtle change where the original image shows through more. Lower means a sharper face, but pixels fly across the whole image. |
   | **algorithm** | fast / optimal | **fast** (the default) is a quick swap-based solver and looks nearly as good. **optimal** finds the mathematically best answer but gets very slow above about 128. |

5. Click **start!** A progress window shows the face forming. When it finishes, the result is saved as a new preset in the dropdown, so you can replay it and save GIFs any time.

### Examples

**Your dog becomes you.** Use a front-facing photo of the dog. Line up its eyes with yours in the overlap preview, keep the default settings and click start. Dogs and cats work well because their faces have eyes and a nose in roughly the right places.

**A sunset becomes you.** A colorful landscape with no face. Don't bother lining anything up. Set proximity importance low (around 5) so the colors can travel freely, and your face appears in sunset colors.

**Barely-there you.** Use a photo of your apartment with proximity importance high (around 30). The room stays mostly where it is and your face shows up as a faint ghost. This is good for a subtle reveal GIF.

**You become you.** Use a different photo of yourself as the source. It's a quick way to test how recognizable your target is.

**Somebody else's face, one time only.** Click the **target** image in the settings window ("change target image") to use any other face for that one run without changing the built-in target. Custom targets always use a flat mask.

### Drawing mode (desktop)

Click ✏, pick a color and draw. Whatever you draw rearranges into your face in real time. It's a quick way to show the app off without hunting for an image.

### Where your work is saved

Presets you make in the app are saved automatically and survive restarts. They're stored under the key `samsara_presets` in the app's settings file (on Windows, in `%APPDATA%\samsara`). The web version stores them in the browser's local storage. To start fresh, delete that folder or clear the site's storage.

---

## 6. Build the web version

The same app runs in a browser through WebAssembly.

```
cargo install --locked trunk
trunk serve --release --open
```

This builds the site and opens it at <http://127.0.0.1:8080>. Leave `trunk serve` running while you work; it rebuilds when files change.

On the web version:

- Drawing mode is turned off. That's a limit of the original code, not something new here.
- Generation runs in a Web Worker (`worker.js`), so the page doesn't freeze.
- If you see an old version, hard-refresh with Ctrl+F5, or add `#dev` to the URL to skip the offline cache.

To publish the site, run `trunk build --release` and upload the `dist/` folder to any static host (GitHub Pages, Cloudflare Pages, Netlify). The included `.github/workflows/cf_pages.yml` deploys to a Cloudflare Pages project named `samsara` on every push. It only works if you add `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` secrets to the GitHub repo. If you don't want that, delete the file.

---

## 7. Ship a release

`.github/workflows/release.yaml` builds Windows, macOS and Linux packages named `samsara`. It runs only when you start it by hand. On GitHub, go to **Actions → Build & Package (Windows, macOS, Linux) → Run workflow**. When it finishes, download the builds from that run's page and attach them to a release.

If you don't need prebuilt downloads, the single `target/release/samsara.exe` from step 4 is all anyone needs.

---

## 8. Troubleshooting

**The presets still turn into Obama.** You changed the target but didn't re-bake, or you re-baked but didn't rebuild. Run `--bake-presets`, then `cargo run --release`. If it's still Obama, the app may be loading old saved presets. Clear them as described under "Where your work is saved."

**My face comes out as mush.** The photo needs more contrast, or the mask is covering the wrong area. Try a better-lit photo, line up the eyes in the overlap preview, or hand-paint the mask.

**The background of my photo shows up as noise.** The mask is giving the background too much weight. Paint the background black in `weights256.png`, then re-bake.

**`run this from the repo root`** You ran `--set-target` from a different folder. `cd` into the folder with `Cargo.toml` and try again.

**Optimal algorithm never finishes.** It's slow at high resolutions. Use fast, or drop the resolution to 128 or below.

**Windows: `link.exe not found`** The Visual Studio C++ Build Tools are missing. See step 1.

**First build takes forever.** That's normal: about 5 minutes the first time, then seconds.

---

## 9. How it works (the short version)

1. The source and target are both cut into a grid of cells, 128×128 by default.
2. The solver assigns every source cell to exactly one target cell. Each assignment is scored on two things: how close the colors are (weighted by the mask, so mistakes on your face cost more than mistakes on the background) and how far the cell has to travel (that's proximity importance).
3. The fast algorithm starts from a rough guess and keeps swapping pairs of cells whenever a swap lowers the total score. The optimal algorithm solves it exactly with the Hungarian method.
4. The animation is a particle simulation. Each cell is a particle that flies from its start position to its assigned spot, and the GPU draws it with shaders in `src/shaders/`.

That pixel-to-spot mapping is exactly what ends up in each preset's `assignments.json`.

### Where things live

| Path | What's there |
|---|---|
| `src/main.rs` | Startup, plus the `--set-target` and `--bake-presets` commands |
| `src/app/bake.rs` | The code behind those two commands |
| `src/app/calculate/` | The solvers and the built-in target and mask |
| `src/app/gui.rs` | All the buttons and windows |
| `src/app/morph_sim.rs` | The particle animation |
| `src/app/gif_recorder.rs` | GIF export |
| `presets/` | The built-in presets |
| `index.html`, `worker.js`, `assets/` | Web version |
