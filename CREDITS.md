# VioletHue credits

The [MIT License](LICENSE) covers VioletHue’s original code. Third-party components keep their own terms. The [Rust inventory](THIRD-PARTY.md) lists every locked package. Each media release should include the complete notices and [matching source archive](RELINK.md).

## Browser and typography

- The standard [Full build](JAVASCRIPT.md) uses [nskpaun’s Violet Ladybird port](https://github.com/nskpaun/violet-ladybird/tree/87027179b20eb77ca7313b6fac64d8f5db18805b) for its ARM64 build, embedding API and bundle tools. [Ladybird](https://github.com/LadybirdBrowser/ladybird/tree/21702e463c62b3d82f1994be8726c43689713f33) provides LibWebView, LibWeb, LibJS and the helper processes. The release includes the port bridge and Ladybird engine. See the bundled notices and engine source archive for their dependencies. The Rust inventory covers the app’s Cargo dependencies only.

- [VioletOS Ladybird](https://github.com/Immortal-Protocols/VioletOS/tree/f463ad0a553aa2a6525db57d155348500a086d3d/apps/open/ladybird) provides the native Rust browser, networking, style, layout, article extraction and painting. The Violet SDK provides the on-device UI and fonts. See the [VioletOS notice](engine/LICENSE-VioletOS).
- [Ladybird](https://github.com/LadybirdBrowser/ladybird) provides the Rust HTML parser and AK bindings. See the [Ladybird notice](engine/LICENSE-Ladybird). [Preparation](tools/prepare.py) pins both source trees. VioletHue adaptations live in this repository.
- [Source Serif 4](https://github.com/adobe-fonts/source-serif) Regular and Semibold are by Adobe. The packaged fonts use the [SIL Open Font License 1.1](fonts/LICENSE.md).
- The [SDK fonts](https://github.com/Immortal-Protocols/VioletOS/tree/f463ad0a553aa2a6525db57d155348500a086d3d/apps/lib/violet/fonts) include Go by the Go Authors (BSD 3-Clause) and Inter (SIL OFL 1.1). The source kit also carries Geist Mono, Space Grotesk, the Mona and Noto Emoji credits (SIL OFL 1.1) and the Unicode data notice. See `build/sdk/apps/lib/violet/fonts` in the archive.
- [Reeeed](https://github.com/nate-parrott/reeeed) inspired the Reader presentation.

## Ad blocking

- [The EasyList authors](https://easylist.to/) maintain [EasyList and EasyPrivacy](https://github.com/easylist/easylist/tree/2657c4c8684708005658518270308e3f2709cbdc). VioletHue [selects and deduplicates host rules](tools/filter_lists.py), adds local and SDK rules and compiles a compact index. The [adapted list](engine/filters.txt) and compiled filter data use [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) under the [upstream license](https://easylist.to/pages/licence.html).
- Ladybird uses [adblock-rust](https://github.com/brave/adblock-rust) for network and cosmetic filtering. VioletHue supplies the local rules and site exceptions.
- [uBlock Origin](https://github.com/gorhill/uBlock/wiki/Strict-blocking) informed navigation blocking. The Rust implementation includes no extension code.

## CSS layout

The row flex and grid adapter uses [Taffy 0.7.7](https://crates.io/crates/taffy/0.7.7) with the tree, flexbox, grid and standard library features. Taffy’s contributors and the original Stretch authors are credited in the [MIT notice](engine/LICENSE-Taffy.md). VioletHue builds a short-lived tree for each supported container and uses the existing browser for measurement, text, links, controls and drawing.

The additional dependencies brought in by this integration are [grid 0.15.0](https://crates.io/crates/grid/0.15.0) by Armin Becher ([MIT](engine/LICENSE-grid)), [slotmap 1.1.1](https://crates.io/crates/slotmap/1.1.1) by Orson Peters ([Zlib](engine/LICENSE-slotmap)) and the build dependency [version_check 0.9.5](https://crates.io/crates/version_check/0.9.5) by Sergio Benitez ([MIT option](engine/LICENSE-version_check)).

## Video playback

VioletOS Ladybird supplies the player, HTTP byte-range reader and FFmpeg adapter under the [VioletOS license](engine/LICENSE-VioletOS). [The build script](tools/media.py) adapts a copy of the shim to limit resolution, stream count and frame formats. It leaves the SDK unchanged.

The ARM64 player statically links selected components of [FFmpeg 8.1.4](https://ffmpeg.org/releases/ffmpeg-8.1.4.tar.xz) under [LGPL 2.1 or later](engine/LICENSE-FFmpeg). [The configuration](tools/media.sh) selects MOV/MP4, H.264, AAC and audio resampling. [Relinking instructions](RELINK.md) explain how to replace FFmpeg and build the browser without the development workspace.

Ladybird dynamically loads FFmpeg 9.0.2 with its own codec configuration. The [engine archive](https://github.com/JSuttHoops/VioletHue/releases/latest/download/violethue-engine-source.tar.gz) includes the FFmpeg source, configuration and Ladybird build recipes. See [RELINK.md](RELINK.md).

## Graphics and other dependencies

The release archive includes the [Rust standard library notices](https://rust-lang.org/policies/licenses/) and the musl copyright notice. The browser uses the Mozilla trust roots distributed by `webpki-roots` (CDLA-Permissive-2.0). The build uses `cbindgen` (MPL-2.0) to generate bindings. Vendored sources and upstream notices accompany the build tools and libraries.

- [percent-encoding](https://crates.io/crates/percent-encoding) and [base64](https://crates.io/crates/base64) decode embedded SVG data before the same static image checks used for downloaded icons.

- [image-webp](https://crates.io/crates/image-webp) decodes static WebP images. [resvg and usvg](https://github.com/linebender/resvg) and [tiny-skia](https://github.com/linebender/tiny-skia) render the supported SVG subset.
- [Serde and serde_json](https://serde.rs/), [url](https://github.com/servo/rust-url), [libc](https://github.com/rust-lang/libc), [fontdue](https://github.com/mooman219/fontdue), [rustls](https://github.com/rustls/rustls), [webpki-roots](https://github.com/rustls/webpki-roots) and [miniz_oxide](https://github.com/Frommi/miniz_oxide) support the app and SDK adapter. [Cargo.lock](Cargo.lock) records exact versions.
- The host visual checks use [Pillow](https://python-pillow.org/), [psutil](https://github.com/giampaolo/psutil) and optionally [Playwright](https://playwright.dev/python/) with Google Chrome. These tools run on the development computer.

## Screenshots

These captures show how VioletHue renders third-party pages. Names, logos and page content belong to their respective owners. Their appearance does not imply endorsement. The gallery is excluded from the relinking archive.

- [CG4: The Globule and the Galaxy](https://science.nasa.gov/image-article/apod-2024-may-21-cg4-the-globule-and-the-galaxy/) on NASA's Astronomy Picture of the Day. Image by CTIO, NOIRLab, DOE, NSF and AURA. T. A. Rector, D. de Martin and M. Zamani processed the image.
- [Pillars of Creation](https://science.nasa.gov/image-article/apod-2022-october-20-pillars-of-creation/) on NASA's Astronomy Picture of the Day. Science by NASA, ESA, CSA, STScI and the NIRCam team. Joseph DePasquale, Anton M. Koekemoer and Alyssa Pagan processed the image.
- [Nebula](https://en.wikipedia.org/wiki/Nebula) by [Wikipedia contributors](https://en.wikipedia.org/w/index.php?title=Nebula&action=history), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Reader reformats the article for the phone.
- The tab switcher also shows the [Rust homepage](https://rust-lang.org/).
