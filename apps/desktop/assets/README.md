# Interface assets

Flick embeds its interface assets in the executable so icons and typography work independently of the working directory or installed system fonts.

Fonts live in `packages/brand/fonts/` (not under this folder):

- `Inter.ttf`: Inter variable font from the [Google Fonts Inter package](https://github.com/google/fonts/tree/main/ofl/inter), licensed under the SIL Open Font License in `OFL.txt`.
- `Geist.ttf` and `GeistMono.ttf`: the Geist and Geist Mono variable fonts 1.800 from the Google Fonts [Geist](https://github.com/google/fonts/tree/121c8e30e2/ofl/geist) and [Geist Mono](https://github.com/google/fonts/tree/121c8e30e2/ofl/geistmono) packages (`Geist[wght].ttf`, `GeistMono[wght].ttf`), licensed under the SIL Open Font License in `Geist-OFL.txt` (both packages ship the same license text). They are the Vercel style's interface and monospaced fonts.
- `Inter-Medium.ttf`, `Inter-SemiBold.ttf`, `Inter-Bold.ttf`, `Geist-Medium.ttf`, `Geist-SemiBold.ttf`, and `Geist-Bold.ttf`: static weights cut from the two variable fonts above, because GPUI 0.2.2 on macOS draws a variable font only at its default weight. They were made with fontTools 4.60.1, for example `fonttools varLib.instancer Inter.ttf opsz=14 wght=600 --static --update-name-table -o Inter-SemiBold.ttf` (Geist has no `opsz` axis), and stay under their fonts' licenses.

Brand artwork lives in `packages/brand/`:

- `flick.png` — the only brand mark (lilac + amber bee / play). Drawn in sidebars, the Windows title bar, the welcome page, and the README.
- `flick.ico` — multi-size Windows icon built from `flick.png` by `scripts/make-ico.mjs`, embedded into `flick.exe` by `apps/desktop/build.rs` so Explorer shows the brand mark.

UI icons are not stored under this folder. The desktop app draws them from the [`cpui-icons`](https://cpui.io/icons/) crate at runtime; Flick's semantic names map to CPUI icons in `apps/desktop/src/assets.rs`.

Interface colors, metrics, fonts, and icons come from the selected style in `apps/desktop/src/theme.rs`: macOS, Windows, or GNOME, or one of the company design systems. Those take their tokens and component specs from Cloudflare's Kumo, Vercel's Geist, Linear's stylesheets, and PostHog's Lemon UI, and use no company logos. Video content retains its original colors.
