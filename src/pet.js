// The pet's brain: mood from Claude, random little behaviours, dragging, gravity and the parachute.
const P = document.getElementById('pet');
const bubble = document.getElementById('bubble');
const fxLayer = document.getElementById('fx');
const pupils = [...document.querySelectorAll('.eye-open, .eye-wide')];
const call = api.call;

let mood = { state: 'idle', label: '' };
let cfg = { gravity: true, sound: true, size: 1 };
let action = null, actionTimer = 0, sleeping = false, mode = null; // mode: held|fall|tumble|chute|walk
let lastActivity = Date.now(), lastPoke = 0, sayUntil = 0, dir = 1;
let drag = null, pos = { x: 0, y: 0 }, clicks = [], rub = { d: 0, t: 0, x: 0, y: 0 }; // declared up here: life() reads drag on load

// [eyes, mouth] per state/action/mode
const FACES = {
  idle: ['open', 'smile'], sleep: ['closed', 'flat'], working: ['open', 'flat'], waiting: ['wide', 'smile'], prompt: ['wide', 'o'],
  yawn: ['closed', 'o'], stretch: ['closed', 'grin'], exercise: ['open', 'grin'], squats: ['open', 'flat'], spin: ['happy', 'grin'],
  backflip: ['happy', 'grin'], dance: ['happy', 'grin'], excited: ['happy', 'grin'], happy: ['happy', 'grin'], done: ['happy', 'grin'],
  look: ['open', 'smile'], wave: ['happy', 'grin'], sneeze: ['closed', 'o'], sad: ['closed', 'flat'], shrug: ['open', 'flat'],
  alert: ['wide', 'o'], land: ['closed', 'flat'], hop: ['happy', 'smile'],
  held: ['wide', 'o'], fall: ['wide', 'o'], tumble: ['closed', 'o'], chute: ['happy', 'grin'], walk: ['open', 'smile'],
};
const DUR = { yawn: 2600, stretch: 2000, exercise: 3200, squats: 3200, spin: 1000, backflip: 1200, dance: 3200, excited: 1800,
  happy: 1300, done: 2600, look: 3000, wave: 2000, sneeze: 1700, sad: 1600, shrug: 1300, alert: 900, land: 400, hop: 600 };

function render() {
  const base = sleeping ? 'sleep' : mood.state;
  P.className = `st-${base}${action ? ' a-' + action : ''}${mode ? ' m-' + mode : ''}`;
  const [eyes, mouth] = FACES[mode && mode !== 'walk' ? mode : action || (mode || base)] || FACES.idle;
  P.dataset.eyes = eyes;
  P.dataset.mouth = mouth;
  P.style.setProperty('--dir', dir);
  document.body.classList.toggle('chute', mode === 'chute');
  showBubble();
}

function play(name, then) {
  if (mode && mode !== 'walk') return;
  if (name === 'walk') return walk();
  clearTimeout(actionTimer);
  action = null; render(); void P.offsetWidth; // restart the CSS animation if it's the same trick
  action = name; render();
  (EFFECTS[name] || (() => {}))();
  actionTimer = setTimeout(() => { action = null; render(); then && then(); }, DUR[name] || 1500);
}

// ---------- speech bubble ----------
let sayText = '';
function say(text, ms = 2600) { sayText = text; sayUntil = Date.now() + ms; showBubble(); setTimeout(showBubble, ms + 20); }
// With several projects busy, the bubble takes turns showing each one, prefixed with its color and name.
let turn = 0;
const busy = () => (mood.list || []).filter((p) => p.state !== 'idle');
function elapsed(since) {
  const s = Math.floor((Date.now() - since) / 1000);
  if (!since || s < 20) return '';
  return s < 60 ? ` · ${s}s` : ` · ${Math.floor(s / 60)}m ${String(s % 60).padStart(2, '0')}s`;
}
function showBubble() {
  let text = '', alert = false, dots = false, project = '';
  const list = busy(), many = list.length > 1;
  if (Date.now() < sayUntil) text = sayText;
  else if (mood.state === 'prompt') {
    const asking = list.filter((p) => p.state === 'prompt');
    alert = true;
    project = asking.length === 1 && many ? asking[0].project : '';
    text = project ? 'needs you!' : mood.label;
  } else if (many && !sleeping) {
    const p = list[turn % list.length];
    project = p.project;
    if (p.state === 'waiting') text = 'your turn';
    else { text = p.label.replace(/…$/, ''); dots = true; } // elapsed times live in the project list
  } else if (mood.state === 'waiting') text = 'Your turn! ✨';
  else if (mood.state === 'working' && !sleeping) {
    const p = list[0];
    text = (mood.label || 'Working').replace(/…$/, '') + (p ? elapsed(p.since) : '');
    dots = true;
  }
  bubble.classList.toggle('show', !!text && mode !== 'chute');
  bubble.classList.toggle('alert', alert);
  if (!text) return;
  bubble.textContent = '';
  if (project) {
    const dot = document.createElement('i');
    dot.className = 'dot';
    dot.style.background = projectColor(project);
    bubble.append(dot, project + ' ');
  }
  const span = document.createElement('span');
  span.textContent = text;
  if (dots) span.className = 'cursor'; // a blinking terminal block while Claude works
  bubble.appendChild(span);
  bubble.title = list.length ? list.map((p) => `${p.project}: ${p.state === 'working' ? p.label : p.state}`).join('\n') + '\nClick for all projects' : text;
}
setInterval(() => { turn++; if (busy().length) showBubble(); }, 2600); // next project, and keep elapsed times fresh

// ---------- pixel particles ----------
// each sprite is a tiny pixel map drawn with box-shadows (3px pixels), so effects match Clawd
const SPRITES = {
  heart: ['#F0667A', ['.X.X.', 'XXXXX', 'XXXXX', '.XXX.', '..X..']],
  spark: ['#F5B544', ['..X..', '..X..', 'XX.XX', '..X..', '..X..']],
  note: ['#8F7BD1', ['..XX', '..X.', '..X.', 'XXX.', 'XX..']],
  z: ['#7E96C9', ['XXXX', '..X.', '.X..', 'XXXX']],
  bang: ['#D9573B', ['XX', 'XX', 'XX', '..', 'XX']],
  q: ['#87867F', ['.XXX.', 'X...X', '...X.', '..X..', '.....', '..X..']],
  sweat: ['#7CC4F2', ['.X.', 'XXX', 'XXX', '.X.']],
};
function particle(kind, _text, x, y, extra = {}) {
  const el = document.createElement('div');
  el.className = 'p ' + kind;
  const sp = SPRITES[kind];
  if (sp) {
    const [color, map] = sp, shadows = [];
    map.forEach((row, j) => [...row].forEach((c, i) => { if (c === 'X') shadows.push(`${i * 3}px ${j * 3}px 0 ${color}`); }));
    el.style.boxShadow = shadows.join(',');
  }
  el.style.left = x + 'px'; el.style.top = y + 'px';
  for (const [k, v] of Object.entries(extra)) el.style.setProperty(k, v);
  fxLayer.appendChild(el);
  setTimeout(() => el.remove(), 2800);
}
const rnd = (a, b) => a + Math.random() * (b - a);
const burst = (kind, _c, n, spread = 34) => { for (let i = 0; i < n; i++) setTimeout(() => particle(kind, '', 56 + rnd(-spread, spread), rnd(30, 44), { '--dx': rnd(-14, 14) + 'px' }), i * 140); };
function confetti() {
  const colors = ['#D97757', '#F5B544', '#7CC4F2', '#8F7BD1', '#F0667A', '#7FB77E'];
  for (let i = 0; i < 22; i++) particle('confetti', '', 58, 46, { background: colors[i % colors.length], '--dx': rnd(-70, 70) + 'px', '--dy': rnd(-80, 6) + 'px' });
}
const EFFECTS = {
  happy: () => burst('heart', ['♥'], 4),
  excited: () => burst('spark', ['✦', '✧'], 5, 40),
  done: () => { confetti(); burst('spark', ['✦'], 3, 40); },
  dance: () => burst('note', ['♪', '♫'], 6, 40),
  exercise: () => { setTimeout(() => particle('sweat', '', 92, 48), 900); setTimeout(() => particle('sweat', '', 22, 50, { '--dx': '-4px' }), 2000); say(['one, two!', 'feel the burn!', 'gains ✦'][Math.floor(rnd(0, 3))], 2400); },
  squats: () => { setTimeout(() => particle('sweat', '', 92, 48), 1200); say('do you even lift?', 2400); },
  alert: () => particle('bang', '', 98, 30),
  shrug: () => particle('q', '', 96, 30),
  look: () => Math.random() < .4 && setTimeout(() => particle('q', '', 96, 30), 1400),
  sneeze: () => setTimeout(() => say('Achoo!', 1400), 1000),
  yawn: () => Math.random() < .5 && say('*yaaawn*', 2000),
  wave: () => say(['hi there!', 'hey!', 'hello ✦'][Math.floor(rnd(0, 3))], 1800),
  backflip: () => setTimeout(() => burst('spark', ['✦'], 3), 900),
};

// ---------- sound (tiny WebAudio chimes, off when muted) ----------
let ctx;
function chime(notes) {
  if (!cfg.sound) return;
  try {
    ctx = ctx || new AudioContext();
    notes.forEach((f, i) => {
      const o = ctx.createOscillator(), g = ctx.createGain(), t = ctx.currentTime + i * 0.11;
      o.type = 'sine'; o.frequency.value = f;
      g.gain.setValueAtTime(0.0001, t); g.gain.exponentialRampToValueAtTime(0.12, t + 0.02); g.gain.exponentialRampToValueAtTime(0.0001, t + 0.35);
      o.connect(g).connect(ctx.destination); o.start(t); o.stop(t + 0.4);
    });
  } catch {}
}

// ---------- sleep ----------
function goSleep() { if (sleeping) return; play('yawn', () => { sleeping = true; render(); }); }
function wake(quiet) { if (!sleeping) return; sleeping = false; lastActivity = Date.now(); render(); if (!quiet) play('stretch'); }
setInterval(() => { if (sleeping && !mode) particle('z', 'z', 86, 40); }, 1700);

// ---------- Claude ----------
api.on('mood', (m) => {
  const prev = mood.state;
  mood = m;
  if (m.state !== 'idle') { lastActivity = Date.now(); if (sleeping) wake(true); }
  if (m.state === 'working' && prev !== 'working' && !action) play('hop');
  render();
});
api.on('fx', (name) => {
  lastActivity = Date.now();
  if (sleeping) wake(true);
  if (name === 'done') { play('done'); say('All done! ✓', 3000); chime([660, 880, 1320]); }
  else if (name === 'alert') { play('alert'); chime([880, 660]); }
  else play(name);
});
api.on('trick', (t) => {
  lastPoke = Date.now();
  if (t === 'sleep') return goSleep();
  if (t === 'wake') return wake();
  wake(true);
  play(t);
});
api.on('say', (t) => say(t, 3000));
api.on('cfg', (c) => { cfg = c; });

// ---------- random life ----------
const IDLE_TRICKS = [['look', 4], ['hop', 2], ['wave', 1], ['yawn', 2], ['stretch', 2], ['exercise', 1.2], ['squats', 1], ['spin', 1],
  ['dance', 1], ['excited', 1], ['walk', 4], ['sneeze', .4], ['backflip', .5], ['think', 1.5]];
const THOUGHTS = ['♪ la la la', 'hmm…', 'so cozy here', 'pet me?', 'boop!', 'is it snack time?', 'watching you code', 'drag me up high!',
  'I believe in you', 'tiny break?', 'drink some water!', 'nice cursor', 'zoom zoom', 'ready when you are'];
function pick(list) {
  let r = Math.random() * list.reduce((s, [, w]) => s + w, 0);
  for (const [n, w] of list) if ((r -= w) <= 0) return n;
  return list[0][0];
}
function sleepAfter() { const h = new Date().getHours(); return h >= 23 || h < 6 ? 90e3 : 4 * 60e3; }
(function life() {
  setTimeout(life, rnd(7000, 17000));
  if (mode || action || drag || window.noLife) return; // noLife: the docs stage scripts every move
  if (mood.state === 'waiting' && Math.random() < .5) return play('wave');
  if (mood.state === 'working' && Math.random() < .15) return say(['on it!', 'hmm, interesting…', 'almost there', 'typing typing'][Math.floor(rnd(0, 4))], 1800);
  if (mood.state !== 'idle' || sleeping) return;
  if (Date.now() - Math.max(lastActivity, lastPoke) > sleepAfter()) return goSleep();
  const t = pick(IDLE_TRICKS);
  if (t === 'think') return say(THOUGHTS[Math.floor(rnd(0, THOUGHTS.length))], 2600);
  play(t);
})();

// ---------- eyes follow the cursor, and click-through outside the pet ----------
let overPet = null;
api.on('cursor', ({ x, y }) => {
  if (!drag) {
    const el = document.elementFromPoint(x, y);
    const over = !!(el && el.closest('#pet, #bubble.show'));
    if (over !== overPet) { overPet = over; call('ignore', { on: !over }); }
  }
  const r = P.getBoundingClientRect();
  // eyes sit around (60,70) in the pet box; shift up to ~0.7 Clawd-pixel toward the cursor
  const dx = x - (r.left + 60), dy = y - (r.top + 70), d = Math.hypot(dx, dy) || 1, k = Math.min(0.7, d / 120);
  const t = `translate(${(dx / d) * k}px, ${(dy / d) * k}px)`;
  pupils.forEach((p) => { p.style.transform = t; });
});

// ---------- dragging, poking, petting ----------
const ALL = ['happy', 'excited', 'spin', 'wave', 'hop'];

P.addEventListener('contextmenu', (e) => { e.preventDefault(); call('menu'); });
// the bubble is the way into the details: the waiting question, or the list of every project
bubble.addEventListener('click', () => call(mood.state === 'prompt' ? 'open_card' : 'open_panel'));

P.addEventListener('pointerdown', async (e) => {
  if (e.button !== 0) return;
  P.setPointerCapture(e.pointerId);
  stopPhysics();
  const b = await call('bounds');
  pos = { x: b.x, y: b.y };
  drag = { sx: e.screenX, sy: e.screenY, wx: b.x, wy: b.y, moved: false, samples: [] };
});

P.addEventListener('pointermove', (e) => {
  if (!drag) {
    // petting: rubbing the cursor back and forth over the pet
    const now = Date.now();
    if (now - rub.t > 400) rub.d = 0;
    rub.d += Math.hypot(e.screenX - rub.x, e.screenY - rub.y);
    Object.assign(rub, { t: now, x: e.screenX, y: e.screenY });
    if (rub.d > 900 && !action && !mode) { rub.d = 0; if (sleeping) wake(); else { play('happy'); say('purrr~', 1500); } lastPoke = now; }
    return;
  }
  const z = cfg.size || 1, dx = (e.screenX - drag.sx) * z, dy = (e.screenY - drag.sy) * z; // CSS px -> window px
  if (!drag.moved && Math.hypot(dx, dy) < 4) return;
  if (!drag.moved) { drag.moved = true; mode = 'held'; action = null; wake(true); render(); }
  pos = { x: drag.wx + dx, y: drag.wy + dy };
  call('move_to', pos);
  drag.samples.push({ t: performance.now(), x: e.screenX, y: e.screenY });
  if (drag.samples.length > 6) drag.samples.shift();
});

P.addEventListener('pointerup', async () => {
  const d = drag; drag = null;
  if (!d) return;
  if (!d.moved) return poke();
  mode = null; render();
  const s = d.samples, a = s[0], z = s[s.length - 1];
  const dt = a && z && z.t > a.t ? z.t - a.t : 0;
  const zf = (cfg.size || 1) * 16.7; // px per frame
  const v = dt ? { x: ((z.x - a.x) / dt) * zf, y: ((z.y - a.y) / dt) * zf } : { x: 0, y: 0 };
  const b = await call('bounds');
  if (cfg.gravity && b.y < b.floor - 4) fall(b, v);
  else { if (b.y > b.floor) call('move_to', { x: b.x, y: b.floor }); call('rest'); }
});

function poke() {
  const now = Date.now();
  lastPoke = now;
  clicks = clicks.filter((t) => now - t < 1500).concat(now);
  if (sleeping) { wake(); say('huh? oh hi!', 1800); return; }
  if (mood.state === 'prompt') { call('open_card'); return play('hop'); }
  if (clicks.length >= 4) { clicks = []; say('wheee!', 1200); return play('spin'); }
  play(clicks.length === 2 ? 'excited' : ALL[Math.floor(rnd(0, ALL.length))]);
}

// ---------- physics ----------
let phys = null, raf = 0;
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
function stopPhysics() { cancelAnimationFrame(raf); phys = null; if (mode && mode !== 'held') { mode = null; render(); } }

function fall(b, v) {
  clearTimeout(actionTimer); action = null;
  phys = { b, vx: clamp(v.x, -45, 45), vy: clamp(v.y, -35, 35), t0: performance.now(), last: performance.now(), hard: false };
  mode = Math.abs(v.x) + Math.abs(v.y) > 14 ? 'tumble' : 'fall';
  render();
  raf = requestAnimationFrame(step);
}

function step(now) {
  if (!phys) return;
  const { b } = phys, k = Math.min(2.5, (now - phys.last) / 16.7);
  phys.last = now;
  const height = b.floor - pos.y;
  if (mode !== 'chute' && now - phys.t0 > 280 && height > 110 && phys.vy > 0) { mode = 'chute'; render(); }
  if (mode === 'chute') {
    phys.vy += (1.7 - phys.vy) * 0.08 * k;
    phys.vx *= Math.pow(0.94, k);
    pos.x += Math.sin(now / 650) * 0.6 * k;
  } else {
    phys.vy += 0.9 * k;
    phys.vx *= Math.pow(0.99, k);
  }
  pos.x += phys.vx * k; pos.y += phys.vy * k;
  if (pos.x < b.minX || pos.x > b.maxX) { pos.x = clamp(pos.x, b.minX, b.maxX); phys.vx = -phys.vx * 0.5; }
  if (pos.y < b.top) { pos.y = b.top; phys.vy = Math.abs(phys.vy) * 0.3; }
  if (pos.y >= b.floor) {
    pos.y = b.floor;
    call('move_to', pos);
    const chute = mode === 'chute', hard = phys.vy > 18;
    phys = null; mode = null;
    play('land', () => play(chute ? (Math.random() < .5 ? 'excited' : 'happy') : hard ? 'sad' : 'shrug'));
    if (chute) say(['nailed it!', 'wheee!', 'safe landing ✦'][Math.floor(rnd(0, 3))], 1800);
    else if (hard) say('ouch!', 1400);
    call('rest');
    return;
  }
  call('move_to', pos);
  raf = requestAnimationFrame(step);
}

// a little stroll along the floor
async function walk() {
  if (!cfg.gravity) return play('look');
  const b = await call('bounds');
  if (Math.abs(b.y - b.floor) > 3) return;
  pos = { x: b.x, y: b.y };
  let target = clamp(b.x + rnd(60, 260) * (Math.random() < .5 ? -1 : 1), b.minX + 20, b.maxX - 20);
  dir = target > pos.x ? 1 : -1;
  mode = 'walk'; render();
  let last = performance.now();
  const go = (now) => {
    if (mode !== 'walk') return;
    const k = Math.min(2.5, (now - last) / 16.7); last = now;
    pos.x += dir * 1.1 * k;
    if ((dir > 0 && pos.x >= target) || (dir < 0 && pos.x <= target)) {
      mode = null; render(); call('rest');
      return Math.random() < .3 && play('look');
    }
    call('move_to', pos);
    raf = requestAnimationFrame(go);
  };
  raf = requestAnimationFrame(go);
}

// ---------- boot ----------
call('hello').then(({ cfg: c, mood: m }) => { cfg = c; mood = m; render(); setTimeout(() => window.noLife || play('wave'), 600); });
render();
