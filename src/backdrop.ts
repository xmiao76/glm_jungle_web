/**
 * The night the game sits in: a lantern's warmth high up, the river's blue below, a
 * fine grain and a vignette.
 *
 * It is drawn once, on a canvas the size of the window, and again only when the window
 * changes size. Its colours are read from the palette the board art uses
 * (`palette.css`), so the page and the board cannot drift apart.
 *
 * Why a canvas and not a CSS background: a browser repaints whatever lies under a
 * change. Gradients cost it the whole window every time; a canvas costs one copy.
 */
/** The most device pixels per CSS pixel the backdrop is drawn at. It is soft, so more
 * is not seen, and would only cost memory. */
const MAX_SCALE = 2;
/** The least, for the largest windows, so that the canvas stays a few million pixels. */
const MIN_SCALE = 0.5;
/** The canvas's limit, in pixels: about 16 MB, whatever the window. */
const MAX_PIXELS = 4_000_000;
/** The grain, as a small tile of light speckle that is then repeated. */
const GRAIN_TILE = 96;
/** How much of the window the vignette leaves alone, and how dark its edge is. */
const VIGNETTE = { clear: 0.55, opacity: 0.34 };
/** How many frames the palette is waited for before the page is told it never came:
 * ten seconds or so, and none of them spent on anything else. */
const PALETTE_FRAMES = 600;

/** A colour as red, green and blue from 0 to 255. */
type Colour = [number, number, number];

/** The text a palette colour is written as in the page's stylesheet, or nothing. */
function paletteText(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

/** The one wait for the palette, shared by all who wait for it. */
let arrived: Promise<void> | undefined;

/**
 * Resolves once the palette is in the page.
 *
 * It is read from the page's stylesheet, which on a slow network can arrive, or come
 * into effect, only after the page's script has started. In WebKit it was not there when
 * the script began: the backdrop stayed undrawn, and the page logged an error, which was
 * found on the published site. So it is looked for once a frame until it is there. That
 * costs nothing while it waits, and holds nothing else up. A page whose stylesheet never
 * brings it is told so, once, by the rejection.
 */
export function paletteArrived(): Promise<void> {
  return (arrived ??= new Promise((done, reject) => {
    let frames = 0;
    const look = () => {
      if (paletteText("--banner") !== "") return done();
      if (++frames >= PALETTE_FRAMES) {
        reject(new Error('the palette never reached the page: its stylesheet brought no colour "--banner"'));
        return;
      }
      requestAnimationFrame(look);
    };
    look();
  }));
}

/** Reads a palette colour, which the theme writes as `#rrggbb`. */
function palette(name: string): Colour {
  const text = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  const match = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(text);
  if (!match) {
    throw new Error(`the palette has no colour "--${name}" for the backdrop; it reads "${text}"`);
  }
  return [Number.parseInt(match[1], 16), Number.parseInt(match[2], 16), Number.parseInt(match[3], 16)];
}

/** Two colours mixed: `share` of the first, and the rest of the second. */
function mix(first: Colour, second: Colour, share: number): Colour {
  return first.map((channel, index) => channel * share + second[index] * (1 - share)) as Colour;
}

/** A colour for the canvas, at an opacity from 0 to 1. */
function rgba(colour: Colour, alpha = 1): string {
  return `rgba(${colour[0].toFixed(0)}, ${colour[1].toFixed(0)}, ${colour[2].toFixed(0)}, ${alpha})`;
}

/** An ellipse of one colour fading out. Its centre is at shares of the canvas's width
 * and height; its radii are shares of them too. */
function glow(
  context: CanvasRenderingContext2D,
  width: number,
  height: number,
  at: [number, number],
  reach: [number, number],
  colour: Colour,
  opacity: number,
  fade: number,
) {
  context.save();
  context.translate(at[0] * width, at[1] * height);
  // The canvas has no ellipse gradient: a circular one is stretched into one, by
  // making and filling it in a space where it is a circle of radius one. A gradient
  // reads its coordinates where it is filled, not where it was made, so the fill
  // happens before the space is restored.
  context.scale(reach[0] * width, reach[1] * height);
  const fading = context.createRadialGradient(0, 0, 0, 0, 0, 1);
  fading.addColorStop(0, rgba(colour, opacity));
  fading.addColorStop(fade, rgba(colour, 0));
  context.fillStyle = fading;
  context.fillRect(-1, -1, 2, 2);
  context.restore();
}

/** The grain: a tile of speckle, repeated over the canvas. */
function grain(context: CanvasRenderingContext2D, width: number, height: number) {
  const tile = document.createElement("canvas");
  tile.width = GRAIN_TILE;
  tile.height = GRAIN_TILE;
  const speckle = tile.getContext("2d");
  if (!speckle) return;
  const dots = speckle.createImageData(GRAIN_TILE, GRAIN_TILE);
  // A fixed sequence, so that the grain is the same whenever the page is drawn.
  let seed = 0x5eed_2026;
  const next = () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  };
  for (let index = 0; index < dots.data.length; index += 4) {
    dots.data[index] = 255;
    dots.data[index + 1] = 255;
    dots.data[index + 2] = 255;
    // Each speck between clear and lightly visible; on average about three percent.
    dots.data[index + 3] = Math.round(next() * 0.058 * 255);
  }
  speckle.putImageData(dots, 0, 0);
  const pattern = context.createPattern(tile, "repeat");
  if (!pattern) return;
  context.fillStyle = pattern;
  context.fillRect(0, 0, width, height);
}

/**
 * Draws the backdrop over the canvas, at the size it is shown on screen.
 *
 * @param {HTMLCanvasElement} canvas
 */
export function paintBackdrop(canvas: HTMLCanvasElement): void {
  const context = canvas.getContext("2d");
  if (!context) {
    throw new Error("this browser offers the page no surface to draw its backdrop on");
  }
  const [banner, shadow, land, brass, water] = ["--banner", "--shadow", "--land-dark", "--brass-dark", "--water-deep"].map(palette);
  const [shown_width, shown_height] = [canvas.clientWidth, canvas.clientHeight];
  // As sharp as the screen, within the canvas's limit.
  const affordable = Math.sqrt(MAX_PIXELS / Math.max(1, shown_width * shown_height));
  const scale = Math.max(MIN_SCALE, Math.min(MAX_SCALE, window.devicePixelRatio || 1, affordable));
  const width = Math.max(1, Math.round(shown_width * scale));
  const height = Math.max(1, Math.round(shown_height * scale));
  // Setting either size clears the canvas, so neither is set unless it changed.
  if (canvas.width !== width) canvas.width = width;
  if (canvas.height !== height) canvas.height = height;

  // Night, a shade deeper at the top.
  const night = context.createLinearGradient(0, 0, 0, height);
  night.addColorStop(0, rgba(mix(shadow, banner, 0.62)));
  night.addColorStop(1, rgba(banner));
  context.fillStyle = night;
  context.fillRect(0, 0, width, height);
  // The river's blue below, the lantern's brass above it, and the jungle's green.
  glow(context, width, height, [0.88, 1.08], [1.0, 0.7], water, 0.58, 0.64);
  glow(context, width, height, [0.96, 0.08], [0.8, 0.6], brass, 0.24, 0.68);
  glow(context, width, height, [0.14, -0.08], [1.1, 0.7], land, 0.48, 0.62);
  grain(context, width, height);
  // The vignette: clear sight in the middle, darkening to the window's edge, in an
  // ellipse stretched the same way as the glows.
  context.save();
  context.translate(0.5 * width, 0.42 * height);
  context.scale(1.2 * width, 0.9 * height);
  const vignette = context.createRadialGradient(0, 0, VIGNETTE.clear, 0, 0, 1);
  vignette.addColorStop(0, "rgba(0, 0, 0, 0)");
  vignette.addColorStop(1, `rgba(0, 0, 0, ${VIGNETTE.opacity})`);
  context.fillStyle = vignette;
  // Beyond the ellipse the canvas keeps the gradient's last colour, as CSS does.
  context.fillRect(-1, -1, 2, 2);
  context.restore();
}

/**
 * Paints the backdrop, and again whenever the window changes size. Returns what stops
 * that. The palette has to be in the page by then: see `paletteArrived`, which the caller
 * waits for, so that a stylesheet on its way holds nothing else up.
 *
 * @param {HTMLCanvasElement} canvas
 */
export function keepBackdropPainted(canvas: HTMLCanvasElement): () => void {
  let frame = 0;
  const paint = () => {
    frame = 0;
    paintBackdrop(canvas);
  };
  const resized = () => {
    // Once per frame at most, however the window is dragged about.
    frame ||= requestAnimationFrame(paint);
  };
  paint();
  window.addEventListener("resize", resized);
  return () => {
    window.removeEventListener("resize", resized);
    cancelAnimationFrame(frame);
  };
}
