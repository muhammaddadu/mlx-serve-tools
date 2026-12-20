import { createCanvas, ImageData } from '@napi-rs/canvas';
import fs from 'node:fs';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
const W = 720,
  H = 1280;
const canvas = createCanvas(W, H),
  c = canvas.getContext('2d');
const film = createCanvas(1920, 1080),
  fg = film.getContext('2d'),
  raw = Buffer.alloc(1920 * 1080 * 4),
  pixelData = new ImageData(
    new Uint8ClampedArray(raw.buffer, raw.byteOffset, raw.byteLength),
    1920,
    1080,
  );

const fd = {};
for (const clip of ['Home', 'Striped', 'Dad', 'Salon', 'Phone']) {
  fd[clip] = fs.openSync(clip + '.rgba', 'r');
}
const yellow = '#ffda36',
  cream = '#fff7e2',
  red = '#ba1315',
  ink = '#201317',
  dark = '#571a20',
  teal = '#06484c';
const clamp = (x) => Math.max(0, Math.min(1, x)),
  ease = (x) => 1 - (1 - clamp(x)) ** 3;
function bounce(f, d = 6) {
  let k = clamp(f / d) - 1;
  return 1 + 2.55 * k * k * k + 1.55 * k * k;
}
function save(fn) {
  c.save();
  fn();
  c.restore();
}
function pose(x, y, a, z, fn) {
  save(() => {
    c.translate(x, y);
    c.rotate((a * Math.PI) / 180);
    c.scale(z, z);
    fn();
  });
}
function rect(x, y, w, h, color) {
  c.fillStyle = color;
  c.fillRect(x, y, w, h);
}
function line(x, y, X, Y, w, color) {
  c.beginPath();
  c.moveTo(x, y);
  c.lineTo(X, Y);
  c.lineWidth = w;
  c.strokeStyle = color;
  c.stroke();
}
function circ(x, y, r, color) {
  c.beginPath();
  c.arc(x, y, r, 0, Math.PI * 2);
  c.fillStyle = color;
  c.fill();
}
function text(
  str,
  x,
  y,
  size,
  col,
  {
    font = 'Impact',
    weight = '',
    max = 1200,
    edge = 0,
    shade = 0,
    angle = 0,
    skew = 0,
    align = 'center',
    track = 0,
    outline = ink,
    shadow = ink,
  } = {},
) {
  save(() => {
    c.translate(x, y);
    c.rotate((angle * Math.PI) / 180);
    c.transform(1, 0, -skew, 1, 0, 0);
    c.font = (weight ? weight + ' ' : '') + size + 'px "' + font + '"';
    c.letterSpacing = track + 'px';
    c.textAlign = align;
    c.textBaseline = 'alphabetic';
    const m = c.measureText(str),
      dy = (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) * 0.5;
    c.scale(Math.min(1, max / m.width), 1);
    c.lineJoin = 'round';
    c.lineWidth = edge * 2;
    if (shade) {
      c.strokeStyle = shadow;
      c.fillStyle = shadow;
      for (let i = shade; i > 0; i -= 1.5) {
        if (edge) c.strokeText(str, i * 0.55, i + dy);
        c.fillText(str, i * 0.55, i + dy);
      }
    }
    if (edge) {
      c.strokeStyle = outline;
      c.strokeText(str, 0, dy);
    }
    c.fillStyle = col;
    c.fillText(str, 0, dy);
  });
}
function ribbon(s, x, y, w, h, a = 0, bg = red, color = cream) {
  pose(x, y, a, 1, () => {
    save(() => {
      c.transform(1, 0, -0.09, 1, 0, 0);
      rect(-w / 2 + 4, -h / 2 + 5, w, h, ink);
      rect(-w / 2, -h / 2, w, h, bg);
    });
    text(s, 0, 0, h * 0.62, color, { font: 'Arial Black', max: w - 26, track: 1, skew: 0.055 });
  });
}
function ticks(x, y, s, dir) {
  pose(x, y, -4, s, () => {
    for (let i = -1; i <= 1; i++) {
      line(dir * 16, i * 13, dir * (i === 0 ? 70 : 52), i * 35, 11, ink);
      line(dir * 16, i * 13 - 3, dir * (i === 0 ? 70 : 52), i * 35 - 3, 7, yellow);
    }
  });
}
function source(name, frame) {
  const file = fd[name];
  const pos = raw.length * Math.min(72, Math.max(0, Math.round(frame)));
  if (fs.readSync(file, raw, 0, raw.length, pos) !== raw.length) throw Error(name + ' ' + frame);
  fg.putImageData(pixelData, 0, 0);
}
function photo(name, frame, { zoom = 1, cx = 0.5, cy = 0.5 } = {}) {
  source(name, frame);
  const h = 1080 / zoom,
    w = (h * W) / H,
    sx = Math.min(1920 - w, Math.max(0, 1920 * cx - w / 2)),
    sy = Math.min(1080 - h, Math.max(0, 1080 * cy - h / 2));
  c.drawImage(film, sx, sy, w, h, 0, 0, W, H);
}
function grad(y, height, from, to) {
  const g = c.createLinearGradient(0, y, 0, y + height);
  g.addColorStop(0, from);
  g.addColorStop(1, to);
  rect(0, y, W, height, g);
}
function headline(f, top, main, second = false) {
  const xx = 360,
    yy = 827;
  grad(425, 855, '#18051100', '#20040bd4');
  pose(xx, yy, -6, 1 + 0.028 * clamp(f / 37), () => {
    const a = second ? bounce(f + 3) : 1;
    pose(0, -81, 0, a, () =>
      text(top, 0, 0, second ? 85 : 96, cream, { max: 515, skew: 0.09, edge: 5, shade: 7, track: 1 }),
    );
    if (f >= (second ? 5 : 0)) {
      const b = second ? bounce(f - 4) : 0.88 + 0.12 * bounce(f + 1, 7);
      pose(0, 40, 0, b, () =>
        text(main, 0, 0, second ? 148 : 174, yellow, {
          max: 591,
          edge: 6,
          shade: 9,
          skew: 0.09,
          track: 1,
        }),
      );
      if (f > 4) {
        ticks(-250, -86, 0.89, -1);
        ticks(250, -86, 0.89, 1);
      }
    }
  });
}

function expert(f, index, title, sub) {
  const x = 360,
    y = 943,
    z = 1;
  grad(606, 674, '#12051000', '#130610bc');
  pose(x + (index === 1 ? -1 : 1) * (1 - ease((f + 1) / 6)) * 490, y, -4, z, () => {
    ribbon('EXPERT 0' + index, 0, -95, 231, 52, -1);
    pose(0, 3, 0, bounce(f + 2), () => {
      text(title, 0, 0, index === 2 ? 109 : 133, yellow, {
        max: 606,
        skew: 0.085,
        edge: 5,
        shade: 8,
        track: 1,
      });
    });
    if (f >= 12)
      text(sub, 0, 95, 45, cream, { font: 'Arial Black', max: 600, edge: 3, shade: 3, skew: 0.08 });
  });
}
// Track the fascia on the original footage. Keep the central brass reflection.
function rotary(f) {
  const g = fg;
  const points = [
    [0, 162, 123, 96, 77, 0.015],
    [12, 160, 123, 96, 77, 0.005],
    [24, 157, 123, 96, 77, -0.018],
    [36, 151, 123, 97, 77, -0.05],
    [48, 146, 123, 97, 77, -0.088],
    [60, 139, 123, 97, 77, -0.136],
    [72, 134, 123, 97, 77, -0.178],
  ];
  const i = Math.min(5, Math.floor(f / 12)),
    k = f / 12 - i;
  const [, x, y, rx, ry, slant] = points[i].map((v, j) => v + (points[i + 1][j] - v) * k);
  g.save();
  g.translate(752 + 1.5 * x, 356 + 1.5 * y);
  g.scale((1.5 * rx) / 100, (1.5 * ry) / 100);
  g.transform(1, slant * 0.24, slant, 1, 0, 0);
  const circle = (x, y, r) => {
    g.beginPath();
    g.arc(x, y, r, 0, Math.PI * 2);
  };
  const fill = (x, y, r, col) => {
    circle(x, y, r);
    g.fillStyle = col;
    g.fill();
  };
  const border = (x, y, r, s, w) => {
    circle(x, y, r);
    g.strokeStyle = s;
    g.lineWidth = w;
    g.stroke();
  };
  const metal = g.createLinearGradient(-91 + f, -92, 45 + f, 80);
  ['#261016', '#67211a', '#200f10', '#63261b', '#3c0c0b', '#1f090b'].forEach((v, j) =>
    metal.addColorStop(j / 5, v),
  );
  g.beginPath();
  g.arc(0, 0, 101.5, 0, 2 * Math.PI);
  g.moveTo(52, -7);
  g.arc(0, -7, 52, 0, 2 * Math.PI, true);
  g.clip('evenodd');
  fill(0, 0, 103, metal);
  border(0, 0, 100, '#220908', 3);
  border(0, 0, 97, '#ac724458', 1);
  border(0, -7, 57, '#1a0c0b', 9);
  border(0, -7, 54, '#d8a45a', 2.5);
  border(0, -7, 59, '#7d401f', 1.7);
  for (let i = 0; i < 10; i++) {
    const a = ((-38 - 30.7 * i) * Math.PI) / 180;
    const x = 79.4 * Math.cos(a),
      y = 78 * Math.sin(a) - 2;
    fill(x, y + 1, 15, '#fec18166');
    fill(x, y, 15, '#280c0a');
    fill(x, y + 1, 12.9, '#dba666');
    fill(x, y + 1.7, 11.6, '#ffe8b6');
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    g.font = 'bold 18px Arial';
    g.fillStyle = '#271614';
    g.fillText(String((i + 1) % 10), x, y + 2.6);
  }
  g.save();
  g.rotate(0.221);
  g.fillStyle = '#180608';
  g.fillRect(58, -5, 47, 15);
  const lip = g.createLinearGradient(0, -9, 0, 7);
  ['#d19b5c', '#fff1c5', '#ae7037', '#5d2e14'].forEach((s, i) => lip.addColorStop(i / 3, s));
  g.fillStyle = lip;
  g.fillRect(61, -8, 43, 15);
  g.restore();
  const shine = g.createLinearGradient(-110 + f, -95, -42 + f, 68);
  ['#ffdfa845', '#fff7cf06', '#fff0e103', '#fff5c726', '#fff5bb03'].forEach((s, i) =>
    shine.addColorStop(i / 4, s),
  );
  fill(0, 0, 102, shine);
  g.restore();
}

function phone(f) {
  source('Phone', f);
  rotary(f);
  const drift = ease(f / 60);

  const dh = 639 + 25 * drift,
    dw = (dh * 16) / 9,
    top = 468;
  c.drawImage(film, 0, 0, 1920, 40, 360 - dw / 2, 0, dw, top + (40 * dh) / 1080 + 1);
  c.drawImage(
    film,
    0,
    1020,
    1920,
    60,
    360 - dw / 2,
    top + (dh * 1020) / 1080 - 1,
    dw,
    H - top - (dh * 1020) / 1080 + 2,
  );
  c.drawImage(film, 0, 40, 1920, 980, 360 - dw / 2, top + (dh * 40) / 1080, dw, (dh * 980) / 1080);
  const x = 360,
    y = 296;
  pose(x, y, -5, 1, () => {
    if (f >= 2) ribbon('DAVE RECKONS', 0, -128, 330, 60, -1, red, cream);
    if (f >= 13)
      text('EXCHANGE', 0, -22, 116, cream, { skew: 0.07, edge: 5, shade: 6, track: 1, max: 573 });
    if (f >= 35)
      pose(0, 99, 0, bounce(f - 34, 5), () =>
        text('ON FRIDAY!', 0, 0, 135, yellow, { skew: 0.07, edge: 5, shade: 8, max: 612 }),
      );
  });
  if (f < 28) {
    const mag = 0.72 + 0.17 * Math.sin(f * 1.4);
    ticks(135, 536, mag, -1);
    ticks(583, 536, mag, 1);
  }
}
function punchline(f) {
  grad(700, 580, '#14061000', '#140610be');
  const x = 360,
    y = 921;
  if (f < 31) {
    pose(x, y, -4, 0.9 + 0.1 * ease(f / 6), () => {
      text('Trouble is…', 0, 0, 71, cream, {
        font: 'Georgia',
        weight: 'bold italic',
        edge: 3,
        shade: 4,
        max: 563,
      });
    });
  } else {
    pose(x, y, -5, 1, () => {
      ribbon('EXPERT 03', 0, -104, 235, 53);
      text('DAVE', 0, -15, 128, yellow, { skew: 0.08, edge: 5, shade: 7, track: 2 });
      if (f >= 42)
        pose(0, 90, 0, bounce(f - 41, 5), () => {
          text('EATS SOCKS.', 0, 0, 102, cream, { skew: 0.08, max: 580, edge: 5, shade: 7, track: 1 });
        });
    });
  }
}
function end(n) {
  const x = 360,
    yy = 490;
  rect(0, 0, W, H, '#fbf5e8');
  // diagonal sign painter's flourishes

  pose(360, 1100, -6, 1, () => {
    rect(-520, -206, 1040, 550, red);
    rect(-520, -225, 1040, 9, red);
    rect(-520, -249, 1040, 12, red);
  });
  const cy = 388;
  pose(360, cy, -5, 1, () => {
    ribbon('TALK TO A', 0, -145, 315, 72, -1, teal, cream);
    text('CONVEYANCING', 0, -36, 117, red, { max: 602, edge: 3, shade: 5, skew: 0.08 });
    const kick = n >= 21 ? 1 + 0.045 * Math.sin(Math.min(1, (n - 21) / 6) * Math.PI) : 1;
    pose(0, 103, 0, kick, () =>
      text('SOLICITOR.', 0, 0, 159, yellow, { max: 587, edge: 5, shade: 8, skew: 0.085 }),
    );
    ticks(-198, -142, 1, -1);
    ticks(198, -142, 1, 1);
  });
  const r = 191,
    dx = 360,
    dy = 953;
  pose(dx, dy, 0, 0.78 + 0.22 * bounce(n + 1, 8), () => {
    circ(0, 5, r + 9, dark);
    circ(0, 0, r + 9, yellow);
    save(() => {
      c.beginPath();
      c.arc(0, 0, r, 0, Math.PI * 2);
      c.clip();
      source('Striped', n - 25);
      const side = 635;
      c.drawImage(film, 943 - side / 2, 0, side, side, -r, -r, 2 * r, 2 * r);
    });
  });
  if (n >= 51)
    pose(dx, dy + r - 6, -6, bounce(n - 50), () =>
      ribbon('GOOD BOY, DAVE!', 0, 0, 407, 68, 0, yellow, ink),
    );
}
function frame(n) {
  c.resetTransform();
  c.imageSmoothingEnabled = true;
  c.imageSmoothingQuality = 'high';
  if (n < 45) {
    photo('Home', n, { zoom: 1 + 0.075 * ease(n / 43) });
    headline(n, 'BUYING A', 'HOUSE?');
  } else if (n < 90) {
    const f = n - 45;
    photo('Dad', f, { zoom: 1 });
    expert(f, 1, 'YOUR DAD', 'Has an opinion.');
  } else if (n < 140) {
    const f = n - 90;
    photo('Salon', f + 8, { zoom: 1 + 0.04 * ease(f / 14) });
    expert(f, 2, 'YOUR HAIRDRESSER', 'Has an opinion.');
  } else if (n < 211) {
    const f = n - 140;
    phone(f);
  } else if (n < 285) {
    const f = n - 211;
    photo('Striped', f, { zoom: 1 + 0.17 * ease((f - 24) / 5), cy: 0.4, cx: 0.49 });
    punchline(f);
  } else if (n < 339) {
    const f = n - 285;
    photo('Home', f + 11, { zoom: 1.03 + (0.04 * f) / 61 });
    headline(f, 'BUYING OR', 'SELLING?', true);
  } else end(n - 339);
  // Fast diagonal wipes cover only the join. Hold the dog cut dry.
  for (const cut of [45, 90, 140, 285, 339]) {
    const i = n - cut;
    if (i < -4 || i > 4) continue;
    const t = (i + 4) / 8,
      flip = cut === 90 ? -1 : 1;
    pose(W / 2 + flip * (t - 0.5) * W * 1.94, H / 2, flip * 13, 1, () => {
      rect(-W * 0.194, -H, W * 0.398, H * 2, red);
      rect(-W * 0.21, -H, W * 0.02, H * 2, yellow);
      rect(W * 0.145, -H, W * 0.015, H * 2, yellow);
      rect(W * 0.177, -H, W * 0.008, H * 2, yellow);
    });
  }
}
const enc = spawn(
  'ffmpeg',
  [
    '-v',
    'error',
    '-nostdin',
    '-y',
    '-f',
    'rawvideo',
    '-pix_fmt',
    'rgba',
    '-s',
    canvas.width + 'x' + canvas.height,
    '-r',
    '24',
    '-i',
    'pipe:0',
    '-vf',
    'scale=in_range=pc:out_range=tv:out_color_matrix=bt709,format=yuv420p',
    '-c:v',
    'libx264',
    '-crf',
    '15',
    '-preset',
    'fast',
    '-g',
    '48',
    '-colorspace',
    'bt709',
    '-color_primaries',
    'bt709',
    '-color_trc',
    'bt709',
    '-movflags',
    '+faststart',
    'PhoneMaster.mp4',
  ],
  { stdio: ['pipe', 'inherit', 'inherit'] },
);
const exited = once(enc, 'exit');
for (let n = 0; n < 462; n++) {
  frame(n);
  if (!enc.stdin.write(Buffer.from(canvas.data()))) await once(enc.stdin, 'drain');
}
enc.stdin.end();
const [exit] = await exited;
if (exit !== 0) throw Error('Encode failed');
