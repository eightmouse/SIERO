/**
 * Stateless, in stage coordinates centred on the 1280 x 720 stage. No timers, textures or
 * per-frame state survive a reveal. The contours reach past every stage edge, so the
 * painted field covers the whole window, title bar included, at the switch point.
 */
export const duration = 840;
export const switchAt = 0.4;

const palettes = {
  fire:  ["#300e26", "#94202a", "#ff5923", "#ffce62", "火"],
  water: ["#071639", "#104599", "#169dd8", "#86faff", "水"],
  earth: ["#27172a", "#663424", "#c47128", "#ffda73", "土"],
  wind:  ["#032239", "#066456", "#18bf85", "#b5ffe0", "風"],
  light: ["#302041", "#985032", "#ebaa39", "#fff4b6", "光"],
  dark:  ["#07071e", "#2d1256", "#8443e8", "#f0acff", "闇"],
};
type Element = keyof typeof palettes;
type Ctx = CanvasRenderingContext2D;
export function isElement(value: string): value is Element {
  return Object.hasOwn(palettes, value);
}

const { sin, cos, PI } = Math;
const tau = PI * 2;
const gold = "#ffdb86";
const random = (i: number) => (Math.sin(i * 217.37 + 31) * 43758.54 % 1 + 1) % 1;
function ease(t: number, a: number, b: number) {
  const x = Math.min(1, Math.max(0, (t - a) / (b - a)));
  return x * x * (3 - 2 * x);
}

function glow(c: Ctx, x: number, y: number, radius: number, color: string) {
  const g = c.createRadialGradient(x, y, 0, x, y, radius);
  g.addColorStop(0, color);
  g.addColorStop(1, color.slice(0, 7) + "00");
  c.fillStyle = g;
  c.fillRect(x - radius, y - radius, radius * 2, radius * 2);
}

function gem(c: Ctx, x: number, y: number, w: number, h: number, color: string) {
  c.beginPath();
  c.moveTo(x, y - h);
  c.lineTo(x + w, y);
  c.lineTo(x, y + h);
  c.lineTo(x - w, y);
  c.closePath();
  c.fillStyle = color;
  c.fill();
}

// Two travelling contours bound the painted region. Solar and lunar wipes use an iris.
function mask(el: Element, t: number, pad: number) {
  const enter = ease(t, -0.035, 0.395);
  const leave = ease(t, 0.42, 0.97);
  const path = new Path2D();
  if (el === "light" || el === "dark") {
    const radius = 830;
    const outer = el === "light" ? enter : 1 - leave;
    const inner = el === "light" ? leave : 1 - enter;
    for (const [r, sign] of [[radius * outer, 1], [radius * inner, -1]]) {
      if (!r) continue;
      for (let i = 0; i <= 144; i++) {
        const a = i * tau / 144;
        const ripple = el === "light" ? 22 * cos(a * 24) : 48 * sin(a * 7 - t * 11) + 22 * cos(a * 11 - t * 8);
        const d = Math.max(0, r + pad * sign + ripple * Math.min(r / 180, 1));
        const angle = a + (el === "dark" ? d / 480 : 0);
        const x = d * cos(angle), y = d * sin(angle);
        if (!i) path.moveTo(x, y); else path.lineTo(x, y);
      }
      path.closePath();
    }
    return path;
  }

  const step = el === "earth" ? 38 : 6;
  function edge(y: number, p: number, side: number) {
    const a = y / 58 + t * 9;
    let x = -1030 + p * 2060 + side * pad;
    if (el === "earth") x += y * .43 + random(y + side) * 140 - 70;
    if (el === "fire") x += y * .42 + 76 * sin(a * 2) + 36 * sin(a * 4.7) + 10 * sin(11 * a);
    if (el === "wind") x += 138 * sin(a * .54) + 84 * sin(a + 2.4) + y * .23;
    if (el === "water") x += 144 * cos(a * .59) + 34 * sin(a * 1.8) - y * .27;
    return x;
  }
  for (let y = -380; y <= 380; y += step) path.lineTo(edge(y, enter, 1), y);
  for (let y = 380; y >= -380; y -= step) path.lineTo(edge(y, leave, -1), y);
  path.closePath();
  return path;
}

function flames(c: Ctx, t: number) {
  // Rolling tongues of fire. Each spine bends in the rising hot air.
  for (let i = 0; i < 38; i++) {
    const z = random(i);
    const x = -1170 + random(i + 9) * 1760 + t * 580;
    const y = 510 - z * 520 - t * 230;
    const h = 165 + random(i + 15) * 390;
    const curl = sin(i * 7 + t * 10) * 145;
    const g = c.createLinearGradient(x, y, x + h, y - h);
    g.addColorStop(0, "#ff352000");
    g.addColorStop(.58, i % 3 ? "#ff4f16c9" : "#b11630cf");
    g.addColorStop(1, "#ffdc67");
    c.beginPath();
    c.moveTo(x - 100, y + 100);
    c.bezierCurveTo(x + h + curl, y - 100, x + curl, y - h * .65, x + h, y - h);
    c.bezierCurveTo(x + h * .28 + curl, y - h * .52, x + h + curl, y, x - 100, y + 100);
    c.fillStyle = g;
    c.fill();
    if (i % 3 === 0) {
      c.strokeStyle = "#ffae395e";
      c.stroke();
    }
  }
}

function waves(c: Ctx, t: number) {
  for (let i = 0; i < 6; i++) {
    const y = -310 + i * 155 - t * 145;
    const x = -470 + (i * 371 % 990) + t * 410;
    const a = sin(t * 7 + i) * 42;
    const g = c.createLinearGradient(0, y - 130, 0, y + 180);
    g.addColorStop(0, "#a9ffff");
    g.addColorStop(.23, "#0daed6");
    g.addColorStop(.6, "#1051a0");
    g.addColorStop(1, "#041a5400");
    c.beginPath();
    c.moveTo(-810, y + a);
    c.bezierCurveTo(x - 280, y + 220, x - 240, y - 190, x + 12, y - 119);
    c.bezierCurveTo(x + 95, y - 95, x + 92, y - 14, x + 38, y - 22);
    c.bezierCurveTo(x + 108, y - 108, x - 128, y - 46, x + 3, y + 31);
    c.bezierCurveTo(x + 180, y + 120, 440, y - 94, 810, y - a);
    c.strokeStyle = "#d0fffec9";
    c.lineWidth = 3;
    c.stroke();
    c.lineTo(810, y + 315);
    c.lineTo(-810, y + 315);
    c.fillStyle = g;
    c.fill();
    for (let k = 1; k < 5; k++) {
      c.beginPath();
      c.ellipse(x - 75, y + 68, 20 + k * 31 + t * 62, (k + t) * 7, -.1, 0, tau);
      c.strokeStyle = "#89eafe66";
      c.lineWidth = 1;
      c.stroke();
    }
  }
}

function fault(c: Ctx, t: number) {
  for (let i = 0; i < 17; i++) {
    c.save();
    c.rotate(i * tau / 17 + .04 * t);
    const x = 35 + t * t * (160 + random(i) * 500);
    c.translate(x, 0);
    const g = c.createLinearGradient(0, 0, 480, 0);
    g.addColorStop(0, "#ffc65e");
    g.addColorStop(.17, "#99502e");
    g.addColorStop(1, "#351827");
    c.fillStyle = g;
    c.beginPath();
    c.moveTo(0, 0);
    c.lineTo(220, -97);
    c.lineTo(750, -120);
    c.lineTo(755, 145);
    c.lineTo(86, 36);
    c.fill();
    c.beginPath();
    c.moveTo(0, 0);
    c.lineTo(220, -97);
    c.lineTo(86, 36);
    c.fillStyle = "#ffbf5b5e";
    c.fill();
    c.beginPath();
    c.moveTo(-x, 0);
    for (let j = 0; j < 11; j++) c.lineTo(j * 76 - x, (random(i * 31 + j) - .5) * 87);
    c.strokeStyle = "#ff913378";
    c.lineWidth = 8;
    c.stroke();
    c.strokeStyle = "#ffe3a2";
    c.lineWidth = 1.6;
    c.stroke();
    c.restore();
  }
}

function gusts(c: Ctx, t: number) {
  c.rotate(-.27);
  for (let i = 0; i < 30; i++) {
    const y = (i % 3 - 1) * 220 + 160 * sin(i * 13 + t * 4);
    const k = cos(i * 4 + t * 6) * 310;
    const x = (t - .5) * 920 + 135 * (i % 5 - 2);
    c.beginPath();
    c.moveTo(-1050, y - k);
    c.bezierCurveTo(x - 70, y + k * 1.4, x, y - k, 1100, y + k);
    c.bezierCurveTo(x - 45, y - k, x - 135, y + k * 1.4 - 15 - (i % 4) * 30, -1050, y - k);
    const g = c.createLinearGradient(x - 600, 0, x + 600, 0);
    g.addColorStop(0, "#04ffcd00");
    g.addColorStop(.5, i % 4 ? "#29ffbd70" : "#d0ffdbdf");
    g.addColorStop(1, "#05eac000");
    c.fillStyle = g;
    c.fill();
  }
}

function rays(c: Ctx, t: number) {
  c.rotate(t * .42);
  for (let i = 0; i < 64; i++) {
    c.rotate(tau / 64);
    const w = i % 4 === 0 ? 52 : 3 + random(i) * 24;
    c.fillStyle = i % 4 ? "#ffe8a438" : "#ffeab880";
    c.beginPath();
    c.moveTo(8, 0);
    c.lineTo(800, -w);
    c.lineTo(800, w);
    c.fill();
  }
  glow(c, 0, 0, 420, "#fff5b4df");
}

function eclipse(c: Ctx, t: number) {
  c.rotate(3.2 * t);
  for (let i = 0; i < 22; i++) {
    c.rotate(tau / 22);
    const bend = 180 + sin(t * 5 + i) * 120;
    c.beginPath();
    c.moveTo(0, 0);
    c.bezierCurveTo(100, -bend, 420, bend, 850, -185);
    c.bezierCurveTo(370, 390, 180, -bend, 0, 0);
    c.fillStyle = i % 2 ? "#07051bcf" : "#391071ba";
    c.fill();
    c.strokeStyle = i % 3 ? "#8f48f166" : "#dfa3ffc9";
    c.lineWidth = i % 3 ? 5 : 1;
    c.stroke();
  }
  glow(c, 0, 0, 360, "#08031cff");
}

const fields = { fire: flames, water: waves, earth: fault, wind: gusts, light: rays, dark: eclipse };

function motes(c: Ctx, el: Element, t: number) {
  const [, , hue, glint] = palettes[el];
  for (let i = 0; i < 104; i++) {
    const z = random(i + 75);
    const size = 1 + z * z * 6;
    const a = i * 2.4 + (el === "dark" ? 4 * t : 0);
    const r = (random(i) * 630 + t * 490) % 760;
    const x = (random(i) - .5) * 1600;
    const y = (random(i + 29) - .5) * 1000;
    c.save();
    c.globalAlpha *= .36 + .64 * z;
    if (el === "fire") {
      c.translate(x + 420 * (t - .5) + 52 * sin(t * 9 + i), y - 680 * (t - .5));
      c.rotate(.42 + .4 * cos(i + t * 6));
      gem(c, 0, 0, size * .46, size * 2, glint);
    } else if (el === "water") {
      c.translate(x + t * 175, y - sin(t * PI) * (110 + z * 220));
      c.beginPath();
      c.arc(0, 0, size * 1.6, 0, tau);
      c.fillStyle = "#37d3ff69";
      c.fill();
      c.strokeStyle = glint;
      c.stroke();
      gem(c, -size / 2, -size * .72, size * .4, size * .48, "#efffff");
    } else if (el === "wind") {
      c.translate(x + (t - .5) * 1420, y - t * 260 + 68 * sin(i + t * 8));
      c.rotate(-.27 + .34 * cos(i + t * 8));
      gem(c, 0, 0, size * 8, size * .28, glint);
    } else {
      c.translate(r * cos(a), r * sin(a) + (el === "earth" ? 220 * t * t : 0));
      c.rotate(a + t * (el === "earth" ? 5 : 1));
      const w = size * (el === "earth" ? 2 : 1);
      gem(c, 0, 0, w, w * 2.5, glint);
      c.fillStyle = hue;
      c.beginPath();
      c.moveTo(0, -w * 2.5);
      c.lineTo(w, 0);
      c.lineTo(0, w * 2.5);
      c.fill();
    }
    c.restore();
  }
}

// Gilded compass and element mark tie the six fields to SIERO's framed cards.
function seal(c: Ctx, el: Element, t: number) {
  const [ink, , hue, rim, mark] = palettes[el];
  const appear = ease(t, .11, .33), release = ease(t, .47, .71);
  if (!appear || release === 1) return;
  c.save();
  c.globalAlpha *= appear * (1 - release);
  const scale = .54 + .46 * appear + .6 * release;
  c.scale(scale, scale);
  glow(c, 0, 0, 250, ink);
  glow(c, 0, 0, 155, hue + "99");
  for (let side = -1; side <= 1; side += 2) {
    const length = 390 * appear;
    gem(c, side * (length / 2 + 88), 0, length / 2, 1.3, gold);
    gem(c, side * 177, 0, 15, 5, "#fff5c8");
  }
  c.save();
  c.rotate((1 - appear) * -.5 + t * .45);
  for (const r of [78, 85, 109, 132]) {
    c.strokeStyle = r === 132 ? gold + "75" : gold;
    c.lineWidth = r === 85 ? 3 : 1;
    c.beginPath();
    c.arc(0, 0, r, 0, tau);
    if (r === 78) {
      c.fillStyle = ink + "ef";
      c.fill();
    }
    c.stroke();
  }
  for (let i = 0; i < 64; i++) {
    c.rotate(tau / 64);
    if (i % 8) gem(c, 0, 97, 1, i % 2 ? 3 : 6, gold);
    else {
      gem(c, 0, 118, 10, i % 16 ? 25 : 43, gold);
      gem(c, 0, 118, 6, i % 16 ? 18 : 32, ink);
      gem(c, 0, 118, 4, 10, rim);
    }
  }
  c.restore();
  c.fillStyle = "#fff4d1";
  c.font = 'bold 88px "Yu Mincho", "MS Mincho", serif';
  c.textAlign = "center";
  c.textBaseline = "middle";
  c.fillText(mark, 0, 3);
  c.restore();
}

/** The design space: the painted field always covers this whole area around the centre. */
export const STAGE = { w: 1280, h: 720 };

/**
 * Paints one frame on a canvas of `width` x `height` device pixels. The stage-sized design
 * is scaled to cover the canvas (never letterboxed), centred.
 */
export function paintReveal(c: Ctx, el: Element, t: number, width = STAGE.w, height = STAGE.h) {
  const [ink, shade, hue, rim] = palettes[el];
  c.setTransform(1, 0, 0, 1, 0, 0);
  c.clearRect(0, 0, width, height);
  c.save();
  const cover = Math.max(width / STAGE.w, height / STAGE.h);
  c.translate(width / 2, height / 2);
  c.scale(cover, cover);
  c.globalAlpha = ease(t, 0, .09) * (1 - ease(t, .77, 1));
  const path = mask(el, t, 0);
  c.fillStyle = hue + "59";
  c.fill(mask(el, t, 42), "evenodd");
  c.fillStyle = rim + "a8";
  c.fill(mask(el, t, 13), "evenodd");
  c.save();
  c.clip(path, "evenodd");
  const base = c.createLinearGradient(-230, -350, 230, 350);
  base.addColorStop(0, ink);
  base.addColorStop(.52, shade);
  base.addColorStop(1, ink);
  c.fillStyle = base;
  c.fillRect(-STAGE.w / 2, -STAGE.h / 2, STAGE.w, STAGE.h);
  glow(c, (t - .42) * 980, 0, 620, hue + "9c");
  c.save();
  fields[el](c, t);
  c.restore();
  motes(c, el, t);
  c.restore();
  c.lineWidth = 2;
  c.strokeStyle = rim;
  c.stroke(path);
  seal(c, el, t);
  c.restore();
}
