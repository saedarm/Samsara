# samsara
revolutionary new technology that reincarnates any image as sam

![example](example.gif)

samsara rearranges the pixels of any image until they form a face, then animates every pixel flying into place. No new colors are added; it only moves the ones that are already there. It's a fork of [obamify](https://github.com/Spu7Nix/obamify) by Spu7Nix, with a different face.

**Full build and usage guide: [BUILD.md](BUILD.md)**

# Quick start

```
git clone https://github.com/saedarm/samify
cd samify
cargo run --release -- --set-target path/to/your-face.jpg   # make it your face
cargo run --release -- --bake-presets                       # re-solve the built-in presets
cargo run --release                                         # open the app
```

It opens on a main menu with a tuning panel (speed, pull, glide, flocking, chaos and eight one-click "moods"), autoplay (loop / ping-pong / shuffle), an explode button and keyboard shortcuts. Press `h` in the app for the full list.

# How to use

**Use the ui at the top of the window to control the animation, choose between saved transformations, and generate new ones with "reincarnate new image".** You can change the source image and target image, and choose how they are cropped to a square (tip: if both the images are faces, try making the eyes overlap). You can also change these advanced settings:
| Setting               | Description                                                                                     |
|-----------------------|-------------------------------------------------------------------------------------------------|
| resolution            | How many cells the images will be divided into. Higher resolution will capture more high frequency details. |
| proximity importance  | How much the algorithm changes the original image to make it look like the target image. Increase this if you want a more subtle transformation. |
| algorithm             | The algorithm used to calculate the assignment of each pixel. Optimal will find the mathematically optimal solution, but is extremely slow for high resolutions. |

# Installations

### Building from source

1. Install [Rust](https://www.rust-lang.org/tools/install)
2. Run `cargo run --release` in the project folder

#### Running the web version locally
1. Install [Rust](https://www.rust-lang.org/tools/install)
2. Install the required target with `rustup target add wasm32-unknown-unknown`
3. Install Trunk with `cargo install --locked trunk`
4. Run `trunk serve --release --open`

# Contributing

Please open an issue or a pull request if you have any suggestions or find any bugs :)

# How it works

magic (or see the last section of [BUILD.md](BUILD.md))

# Credits

Original project: [obamify](https://github.com/Spu7Nix/obamify) by [Spu7Nix](https://spu7nix.net).
