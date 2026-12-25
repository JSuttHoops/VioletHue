# Mobile CSS and site navigation

VioletHue uses the VioletOS browser's Rust HTML parser, CSS cascade, text metrics and painter. The [source adapter](engine/adapt.rs) checks its insertion points when compiling a copy of the pinned SDK. It does not change the upstream files. A page never has to match a list of publishers.

## CSS coverage in this update

The [MDN CSS reference](https://developer.mozilla.org/en-US/docs/Web/CSS) guided this pass. The table lists **29 newly recognized declaration names** including three legacy aliases. These are subsets of the corresponding properties. The two WebKit mask aliases are additional spellings and are excluded from the count.

| Family | Names | Implemented behavior |
| --- | ---: | --- |
| [Logical dimensions](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/inline-size) | 6 | `inline-size`, `block-size` and their `min-` and `max-` variants use the existing width and height paths. |
| [Logical offsets](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/inset-inline) | 6 | `inset-inline`, `inset-block` with one or two values and the four corresponding start and end longhands. Percentage offsets use the relevant axis. |
| [Logical borders](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/border-block-start) | 4 | `border-block-start`, `border-block-end`, `border-inline-start` and `border-inline-end` use native side borders. |
| [Item alignment](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/place-items) and [individual overrides](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/place-self) | 5 | `place-items`, `place-self`, `align-self`, `justify-items` and `justify-self` support common start, end, center and stretch cases. Flex uses cross-axis alignment. Grid also supports inline alignment of measured items. |
| [Grid gutters](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/gap) | 3 | `grid-gap`, `grid-column-gap`, `grid-row-gap` map to modern gap properties. |
| [Text casing](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/text-transform) and [wrapping](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/text-wrap-mode) | 3 | `text-transform` handles uppercase, lowercase, basic capitalization and none. `text-wrap` and `text-wrap-mode` map wrap and nowrap to native measurement. Narrow lines can still break to fit. |
| [Image masks](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/mask-image) | 2 | `mask` and `mask-image` support one URL on an empty icon box. The mask alpha tints the CSS foreground or background color. |

Logical mappings assume horizontal left-to-right layout. Vertical writing, bidirectional box mapping, locale-specific casing, balanced wrapping, baseline alignment, layered masks, icon fonts and arbitrary stacking contexts remain incomplete. Standard declarations and aliases share cascade ordering and the existing length limits. Parent-relative units and root-relative units use separate bases. CSS media queries keep the initial font size.

[Generated boxes](engine/generated.rs) are added after selector matching and Reader extraction. Up to 256 boxes can carry escaped text, attributes, color, spacing and small static icons. Empty mask boxes accept encoded SVG data URLs or same-origin HTTPS sources that start with a slash or a full HTTPS URL. The total accepted source strings are capped at 64 KiB and each at 4 KiB. Nearby icons share the normal image queue and cache. The browser rejects unsupported SVG nodes and external resources.

## Menu behavior

1. [Discovery](src/web/portable/menus.rs) looks for explicit relationships such as `aria-controls`, `popovertarget`, checkbox labels, and navigation disclosures. Sibling panels and a single suitable navigation landmark in the same banner are fallbacks. A broken or duplicate target ID fails closed.
2. The adapter reads ordinary links in the initial HTML and resolves them through the regular browser URL checks. It skips placeholders and repeated destinations. Up to eight triggers can share lists, with up to 64 destinations per list and 32 KiB of label and URL strings per document. Selecting a destination sends the same navigation request as following a link.
3. The renderer places the button in the header flow. Its 38 CSS pixel hit area follows the painted icon through scrolling and pinned layout. The [navigation sheet](src/ui/sheets.rs) displays the destination host with each entry, scrolls independently and closes with Back, Escape or the close control.
4. A tall fallback list next to a wordmark and a drawer may move simple section links to the front of the sheet. A repeated sticky control for the same drawer can be suppressed. This is a mobile fallback and can differ visually from the scripted site.

Menus that only populate after a script runs, account widgets, arbitrary click handlers and JavaScript transition effects are outside this adapter. Lightweight tabs leave JavaScript off. [JavaScript tabs](JAVASCRIPT.md) use Ladybird’s own layout engine. Links can still lead to pages that require it.

## Public page checks

On the ARM64 emulator, the menu opened on Engadget, Wikipedia, TechCrunch, Ars Technica and The Verge. Engadget's News link and The Verge's Science link both loaded, and Back returned to the article. The latter page still showed low-contrast text over a purple background. The article's skip link remained visible. Some breadcrumbs retained a trailing separator. Hacker News was the comparison page with ordinary text navigation.

These checks use actual page loads. The fallback is based on structure. For example, the browser can combine adjacent desktop and mobile wrappers when both link the same wordmark to the same destination and a single section list can be identified. Unrelated wordmarks keep their own navigation.

## Regression checks

Run the [test script](tools/test.ps1) with `-Lint -Arm64 -Visual -Chrome` from the Windows workspace. The [header fixture](tests/visual/header.html) exercises a centered masthead, a generated arrow and a byline with an inline separator. [Layout tests](tests/mobile_layout.rs) cover geometry and scrolled hit targets. The menu module exercises independent and shared targets, duplicate IDs, misplaced controls and capacity limits. [Interaction tests](tests/interaction.rs) cover active-tab routing and sheet dismissal. Public page comparisons are manual checks, since remote content and linked styles can change.
