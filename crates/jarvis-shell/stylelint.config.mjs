// No hard value in the HUD's styles (JAR-847): a colour, a space, a width, a
// stroke, a shadow, a duration, a layer or a line height is a token of
// `design/tokens.css`, or `calc()`, `min()`, `max()` and `clamp()` of tokens.

const number = String.raw`-?(?:\d*\.)?\d+`;
const separator = String.raw`(?:\s*[,/*+]\s*|\s+-\s+|\s+)`;
// A keyword or a custom property's name. `--p` is the unit: a number of units
// written in a component is a size of its own.
const word = String.raw`(?!--p(?![\w-]))(?:--|-)?[a-zA-Z_][\w-]*(?![\w(-])`;
// What names itself: nothing, the whole and its half, one share, the window.
const kept = String.raw`-?(?:0(?:[a-z]+|%)?|100%|50%|1fr|100v[wh])(?![\w.%])`;
const turn = String.raw`${number}(?:deg|turn)(?![\w-])`;
// A factor inside `calc()`: without a unit, it sizes nothing by itself.
const factor = String.raw`${number}(?![\w.%])`;
// No colour function is here, so `rgb()` or `hsl()` is refused.
const functions =
  "var|calc|min|max|clamp|minmax|repeat|fit-content|env|color-mix|drop-shadow|blur|translate|translateX|translateY|rotate|scale|steps";

const list = (atom) => `(?:${atom})(?:${separator}(?:${atom}))*`;
const call = (name, inner) => `(?:${name})\\(\\s*${list(inner)}\\s*\\)`;

// Four levels of nesting; an empty name is a parenthesis of `calc()`.
let calls = [];
let inner = [word, kept, turn, factor].join("|");
for (let depth = 0; depth < 4; depth++) {
  // A gradient's stops are its drawing: their positions are not sizes.
  const stop = `${inner}|${number}%`;
  calls = [call(`(?:${functions})?`, inner), call("(?:linear|radial|conic)-gradient", stop)];
  inner = [...calls, word, kept, turn, factor].join("|");
}
// One value of a declaration, which the rule splits on spaces.
const named = `/^(?:${[...calls, word, kept, turn, "/"].join("|")})(?:\\s*,)?$/`;

export default {
  plugins: ["stylelint-declaration-strict-value"],
  // The definitions of the tokens, then the pages no release ships.
  ignoreFiles: ["src/lib/design/tokens.css", "src/lib/demo/**", "src/lib/design/specimen/**"],
  overrides: [{ files: ["**/*.svelte"], customSyntax: "postcss-html" }],
  reportNeedlessDisables: true,
  reportDescriptionlessDisables: true,
  reportInvalidScopeDisables: true,
  rules: {
    "color-no-hex": true,
    "color-named": "never",
    "function-disallowed-list": ["/^(rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)$/i"],
    // The strict rule skips custom properties, which could hide any of them: a
    // number with a unit, or a bare one, is a hard value there too.
    "declaration-property-value-disallowed-list": {
      "/^--/": [
        // Any unit, whatever its case; an angle is no size.
        `/(?<![\\w.-])(?!(?:0(?:[a-z]+|%)?|100%|50%|1fr)(?![\\w.%]))-?(?:\\d*\\.)?\\d+(?:e-?\\d+)?(?!(?:deg|turn)(?![\\w-]))(?:[a-z]+|%)(?![\\w-])/i`,
        `/^(?!0$)${number}$/`,
      ],
    },
    "scale-unlimited/declaration-strict-value": [
      [
        // Colour, shadow and stroke.
        "/color$/", "fill", "stroke", "/^background/", "/^border/", "/^outline/", "/shadow$/", "filter",
        "backdrop-filter", "/-width$/", "/-thickness$/", "column-rule", "text-decoration", "/^-webkit-text-stroke/",
        "/^stroke-dash/",
        // Space.
        "/^margin/", "/^padding/", "/gap$/", "/^inset/", "top", "right", "bottom", "left", "translate",
        "transform", "letter-spacing", "word-spacing", "text-indent", "text-underline-offset", "/^scroll-(margin|padding)/",
        // Width.
        "/^(min-|max-)?(width|height|inline-size|block-size)$/", "flex", "flex-basis", "grid", "/^grid-(template(-columns|-rows)?$|auto)/", "/^contain-intrinsic/",
        // Duration, layer, line height.
        "/^transition/", "/^animation/", "z-index", "line-height", "font",
      ],
      {
        ignoreVariables: false,
        ignoreFunctions: false,
        // `flex` takes its shares as bare numbers.
        ignoreValues: { "": named, flex: [named, `/^${number}$/`] },
        disableFix: true,
      },
    ],
  },
};
