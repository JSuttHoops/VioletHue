# VioletHue credits

## Browser and typography

- [VioletOS Ladybird](https://github.com/Immortal-Protocols/VioletOS/tree/ede6453b139adcd96c446c29d8a8f24e11a552da/apps/open/ladybird) provides the native Rust browser, networking, style, layout, article extraction and painting. The Violet SDK provides the on-device UI and fonts. See the [VioletOS notice](engine/LICENSE-VioletOS).
- [Ladybird](https://github.com/LadybirdBrowser/ladybird) provides the Rust HTML parser and AK bindings. See the [Ladybird notice](engine/LICENSE-Ladybird). [Preparation](tools/prepare.py) pins both source trees. VioletHue adaptations live in this repository.
- [Source Serif 4](https://github.com/adobe-fonts/source-serif) Regular and Semibold are by Adobe. The packaged fonts use the [SIL Open Font License 1.1](fonts/LICENSE.md).
- [Reeeed](https://github.com/nate-parrott/reeeed) inspired the Reader presentation.

## Ad blocking

- [The EasyList authors](https://easylist.to/) maintain [EasyList and EasyPrivacy](https://github.com/easylist/easylist/tree/2657c4c8684708005658518270308e3f2709cbdc). VioletHue [selects and deduplicates host rules](tools/filter_lists.py), adds local and SDK rules and compiles a compact index. The [adapted list](engine/filters.txt) and compiled filter data use [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) under the [upstream license](https://easylist.to/pages/licence.html).
- [uBlock Origin](https://github.com/gorhill/uBlock/wiki/Strict-blocking) informed navigation blocking. The Rust implementation includes no extension code.

## CSS layout

The row flex and grid adapter uses [Taffy 0.7.7](https://crates.io/crates/taffy/0.7.7) with the tree, flexbox, grid and standard library features. Taffy’s contributors and the original Stretch authors are credited in the [MIT notice](engine/LICENSE-Taffy.md). VioletHue builds a short-lived tree for each supported container and uses the existing browser for measurement, text, links, controls and drawing.

The additional dependencies brought in by this integration are [grid 0.15.0](https://crates.io/crates/grid/0.15.0) by Armin Becher ([MIT](engine/LICENSE-grid)), [slotmap 1.1.1](https://crates.io/crates/slotmap/1.1.1) by Orson Peters ([Zlib](engine/LICENSE-slotmap)) and the build dependency [version_check 0.9.5](https://crates.io/crates/version_check/0.9.5) by Sergio Benitez ([MIT option](engine/LICENSE-version_check)).

## Video playback

VioletOS Ladybird supplies the player, HTTP byte-range reader and FFmpeg adapter under the [VioletOS license](engine/LICENSE-VioletOS). [The build script](tools/media.py) adapts a copy of the shim to limit resolution, stream count and frame formats. It leaves the SDK unchanged.

The ARM64 player statically links selected components of [FFmpeg 8.1.4](https://ffmpeg.org/releases/ffmpeg-8.1.4.tar.xz) under [LGPL 2.1 or later](engine/LICENSE-FFmpeg). [The configuration](tools/media.sh) selects MOV/MP4, H.264, AAC and audio resampling. To relink a modified version, build the replacement archives with the same configuration, put them in `build/media` and rerun `.\violet.cmd app build violethue` from the workspace.

## Graphics and other dependencies

- [percent-encoding](https://crates.io/crates/percent-encoding) and [base64](https://crates.io/crates/base64) decode embedded SVG data before the same static image checks used for downloaded icons.

- [image-webp](https://crates.io/crates/image-webp) decodes static WebP images. [resvg and usvg](https://github.com/linebender/resvg) and [tiny-skia](https://github.com/linebender/tiny-skia) render the supported SVG subset.
- [Serde and serde_json](https://serde.rs/), [url](https://github.com/servo/rust-url), [libc](https://github.com/rust-lang/libc), [fontdue](https://github.com/mooman219/fontdue), [rustls](https://github.com/rustls/rustls), [webpki-roots](https://github.com/rustls/webpki-roots) and [miniz_oxide](https://github.com/Frommi/miniz_oxide) support the app and SDK adapter. [Cargo.lock](Cargo.lock) records exact versions.
- The host visual checks use [Pillow](https://python-pillow.org/), [psutil](https://github.com/giampaolo/psutil) and optionally [Playwright](https://playwright.dev/python/) with Google Chrome. These tools run on the development computer.

## Screenshots

- [CG4: The Globule and the Galaxy](https://science.nasa.gov/image-article/apod-2024-may-21-cg4-the-globule-and-the-galaxy/) on NASA's Astronomy Picture of the Day. Image by CTIO, NOIRLab, DOE, NSF and AURA. T. A. Rector, D. de Martin and M. Zamani processed the image.
- [Pillars of Creation](https://science.nasa.gov/image-article/apod-2022-october-20-pillars-of-creation/) on NASA's Astronomy Picture of the Day. Science by NASA, ESA, CSA, STScI and the NIRCam team. Joseph DePasquale, Anton M. Koekemoer and Alyssa Pagan processed the image.
- [Nebula](https://en.wikipedia.org/wiki/Nebula) by [Wikipedia contributors](https://en.wikipedia.org/w/index.php?title=Nebula&action=history), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Reader reformats the article for the phone.
- The tab switcher also shows the [Rust homepage](https://rust-lang.org/).
