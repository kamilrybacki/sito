// The sieve on the start page. What stays in it and why is decided by sito itself, in sito.wasm.
const $ = id => document.getElementById(id);
const text = $('pour'), out = $('out'), net = $('net'), layer = $('grains'), why = $('why'), canvas = $('mesh');
const still = matchMedia('(prefers-reduced-motion: reduce)');

const SAMPLES = {
  log: text.value,
  env: `# .env
APP_ENV=production
DATABASE_URL=mysql://shop:Vb7rQ2xw@10.0.3.7:3306/shop
SESSION_SECRET=x7Kq9mPz2Wv4Tn8R3bYcL5dF
MAIL_FROM=no-reply-2026@example.com
RELEASE_ID=6f9619ff-8b86-d011-b42d-00c04fc964ff
SMTP_PASSWORD=hunter2
`,
  lock: `[[package]]
name = "serde"
version = "1.0.228"
checksum = "9a8e94ea7f378bd32cbbd37198a4a91436180c5bb472411e48b5ec2e2124ae9e"

"node_modules/left-pad": {
  "integrity": "sha512-XI5MPzVNApjAyhQzphX8BkmKsKUxD4LdyK24iZeQGinBN9yTQT3bFlCBy/aVx2HrNcqQGsdot8ghrjyrvMCoEA=="
}
FROM node@sha256:3f786850e387550fdab836ed7e6dc881de23001b9f86d081884c7d659a2feaa0
`,
};

const NUMBERS = {
  length: ['characters', 100], digits: ['digits'], capitals: ['capital letters'], hex: ['only hexadecimal'],
  dashes: ['dashes'], slashes: ['slashes'], wordy: ['pairs as in words'], turns: ['taking turns'], variety: ['variety'],
  longest_word: ['longest word', 20], steps: ['steps as in 1234'], written: ['written like Name'],
  called_secret: ['called a secret'], called_public: ['called public'], quoted: ['in quotes'], assigned: ['after = or :'],
};

// ---- the program

let sift;
try {
  const file = await (await fetch(new URL('sito.wasm', import.meta.url))).arrayBuffer();
  const {memory, room, sift: run, answer} = (await WebAssembly.instantiate(file, {})).instance.exports;
  sift = value => {
    const bytes = new TextEncoder().encode(value);
    // Making room can move the memory, so it has to come first.
    const at = room(bytes.length);
    new Uint8Array(memory.buffer, at, bytes.length).set(bytes);
    const length = run();
    return JSON.parse(new TextDecoder().decode(new Uint8Array(memory.buffer, answer(), length)));
  };
} catch {
  why.innerHTML = '<p>Your browser can’t run the sieve, so this is only a picture of what it does with the log.</p>';
}

// ---- the net: wires that give way where something lies on them

let grains = [], width = 0, height = 0, moving = 0;
const DEPTHS = 9, REST = .5;
const wire = (x, depth) => {
  const along = 2 * x / width - 1;
  let y = height * (.2 + .42 * depth) + height * .2 * (1 - along * along);
  for (const grain of grains) {
    const far = (x - grain.x) / 46, off = (depth - REST) * 1.5;
    y += grain.weight * 13 * Math.exp(-far * far - off * off);
  }
  return y;
};

const draw = () => {
  const context = canvas.getContext('2d'), ratio = devicePixelRatio || 1;
  if (canvas.width !== Math.round(width * ratio)) {
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
  }
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  context.clearRect(0, 0, width, height);
  context.strokeStyle = getComputedStyle(net).color;
  context.lineWidth = 1;
  for (let row = 0; row <= DEPTHS; row++) {
    const depth = row / DEPTHS;
    context.globalAlpha = .45 + .55 * depth;
    context.beginPath();
    for (let x = 0; x <= width + 6; x += 6) context.lineTo(x, wire(x, depth));
    context.stroke();
  }
  context.globalAlpha = .7;
  context.beginPath();
  const gap = 15;
  for (let x = -gap * 4; x <= width + gap * 4; x += gap) {
    for (let row = 0; row <= DEPTHS; row++) {
      const depth = row / DEPTHS;
      // The front of the net is closer, so it's wider.
      const at = width / 2 + (x - width / 2) * (.93 + .1 * depth);
      context[row ? 'lineTo' : 'moveTo'](at, wire(at, depth));
    }
  }
  context.stroke();
};

const settle = now => {
  let busy = false;
  for (const grain of grains) {
    const time = still.matches ? 1 : Math.min(1, Math.max(0, (now - grain.born) / 620));
    // Falls, then the net swings a little.
    const fall = Math.min(1, time / .55), swing = Math.max(0, (time - .55) / .45);
    grain.weight = fall < 1 ? 0 : 1 + .7 * Math.sin(swing * Math.PI * 2.2) * (1 - swing) * (1 - swing);
    grain.up = (1 - fall * fall) * (height + 40);
    busy ||= time < 1;
  }
  draw();
  for (const grain of grains) {
    const y = wire(grain.x, REST) - grain.up;
    grain.node.style.transform = `translate(${grain.x - grain.width / 2}px, ${y - 27}px)`;
    grain.node.style.opacity = grain.up > height ? 0 : 1;
  }
  moving = busy ? requestAnimationFrame(settle) : 0;
};
const move = () => { if (!moving) moving = requestAnimationFrame(settle); };

// ---- what lies on it

const short = part => part.why === 'private key' ? 'private key' : `${[...part.text].slice(0, 4).join('')}…`;
let parts = [], chosen;

const place = () => {
  width = net.clientWidth;
  height = net.clientHeight;
  const box = text.getBoundingClientRect(), style = getComputedStyle(text);
  const left = box.left + parseFloat(style.paddingLeft);
  const sign = parseFloat(style.fontSize) * .6;
  const columns = Math.max(10, Math.floor(text.clientWidth / sign));
  const edge = Math.min(width - 14, box.right);
  let end = left - 10;
  for (const grain of [...grains].sort((a, b) => a.column % columns - b.column % columns)) {
    grain.width = grain.node.offsetWidth;
    // Right below the place in the text where it was, if there's room.
    const wanted = left + (grain.column % columns + 2) * sign + grain.width / 2;
    grain.x = Math.min(Math.max(wanted, end + 10 + grain.width / 2), edge - grain.width / 2);
    end = grain.x + grain.width / 2;
  }
  // If they don't fit from the left, they move together from the right.
  let start = edge + 10;
  for (const grain of [...grains].sort((a, b) => b.x - a.x)) {
    grain.x = Math.min(grain.x, start - 10 - grain.width / 2);
    start = grain.x - grain.width / 2;
  }
  move();
};

const catchThem = () => {
  const now = performance.now(), before = new Map(grains.map(grain => [grain.key, grain]));
  const kept = new Map();
  let position = 0, more = 0;
  const all = parts.map(part => part.text).join('');
  const most = innerWidth < 640 ? 3 : 9;
  parts.forEach((part, index) => {
    // Short secrets all have the same name, so that can't tell them apart.
    if (part.name && !kept.has(part.text)) {
      if (kept.size < most) {
        const column = position - (all.lastIndexOf('\n', position - 1) + 1);
        const old = before.get(part.text);
        const node = old?.node ?? Object.assign(document.createElement('button'), {type: 'button'});
        node.textContent = short(part);
        node.dataset.part = index;
        node.setAttribute('aria-label', `${short(part)} stays in the sieve. Show why`);
        kept.set(part.text, {key: part.text, node, column, weight: 1, up: 0, born: old?.born ?? now + 90 * kept.size});
      } else more++;
    }
    position += part.text.length;
  });
  grains = [...kept.values()];
  layer.replaceChildren(...grains.map(grain => grain.node));
  $('more').textContent = more ? `and ${more} more` : '';
  place();
};

const REASONS = {
  network: part => `The network is <b>${Math.round(part.chance * 100)}% sure</b> that this is a secret. `
    + (part.name ? 'From 25%, it is masked.' : 'Strings are masked from 25%, so this one stays.'),
  header: () => 'It stands behind <code>Bearer</code> or <code>Basic</code>. What stands there is a secret by definition.',
  format: () => 'It begins like a known kind of key or token. Ordinary code finds these, the network isn’t asked.',
  name: () => 'What stands in front of it is what passwords are called, and it doesn’t look like an example. Ordinary code finds these, the network isn’t asked.',
  password: () => 'It stands where the password is in an address. Ordinary code finds these, the network isn’t asked.',
  command: () => 'It stands where this program expects a password. Ordinary code finds these, the network isn’t asked.',
  'private key': () => 'It says that it’s a private key. It goes as a whole, from the first line to the last.',
  again: () => 'Nothing around it says what it is. But sito has seen the same string in another place, where something does.',
  checksum: () => 'What stands in front of it says that it’s a checksum or a commit. The network isn’t asked.',
  identifier: () => 'It consists of words and numbers with a line between them, as identifiers do. The network isn’t asked.',
  certificate: () => 'Certificates look like private keys but are public.',
  public: () => 'It looks random and is meant to be seen: a public key, a checksum with a file in front, or the name of a place where a secret is.',
};

const explain = index => {
  const part = parts[index];
  chosen = part?.text;
  for (const node of document.querySelectorAll('[data-part]')) {
    node.setAttribute('aria-pressed', parts[node.dataset.part]?.text === chosen);
  }
  if (!part) {
    why.innerHTML = '<h3>Nothing to look at</h3><p>There’s no string in this text that anybody could take for a secret.</p>';
    return;
  }
  const flat = part.text.length > 40 ? `${part.text.slice(0, 37)}…` : part.text;
  why.replaceChildren();
  const title = Object.assign(document.createElement('h3'), {textContent: part.name ? 'Stays in the sieve' : 'Goes through'});
  const string = Object.assign(document.createElement('p'), {className: 'string', textContent: flat});
  const reason = Object.assign(document.createElement('p'), {innerHTML: REASONS[part.why](part)});
  why.append(title, string, reason);
  if (part.look) {
    const list = document.createElement('dl');
    for (const [name, [label, most = 1]] of Object.entries(NUMBERS)) {
      const value = part.look[name], flag = typeof value === 'boolean';
      const row = document.createElement('div');
      row.innerHTML = `<dt>${label}</dt><dd>${flag ? (value ? 'yes' : 'no') : most > 1 ? Math.round(value) : `${Math.round(value * 100)}%`}</dd><i></i>`;
      row.lastChild.style.setProperty('--much', flag ? +value : Math.min(1, value / most));
      list.append(row);
    }
    const note = Object.assign(document.createElement('p'), {className: 'note', textContent: 'This is all that the network gets to see:'});
    why.append(note, list);
  }
};

// As high as the text, within reason.
const fit = () => {
  text.style.height = 'auto';
  text.style.height = `${Math.min(text.scrollHeight, innerHeight * .45)}px`;
};

const pour = keep => {
  if (!sift) return;
  fit();
  const value = text.value.slice(0, 200_000);
  parts = sift(value).parts;
  out.replaceChildren(...parts.map((part, index) => {
    if (!part.why) return document.createTextNode(part.text);
    const node = Object.assign(document.createElement('button'), {
      type: 'button', className: part.name ? 'caught' : 'passed', textContent: part.name ?? part.text,
    });
    node.dataset.part = index;
    return node;
  }));
  const caught = new Set(parts.filter(part => part.name).map(part => part.text)).size;
  $('count').textContent = caught === 1 ? '1 secret stays in the sieve' : `${caught || 'No'} secrets stay in the sieve`;
  catchThem();
  const same = keep ? parts.findIndex(part => part.why && part.text === chosen) : -1;
  const asked = parts.findIndex(part => part.look && part.name);
  explain(same >= 0 ? same : asked >= 0 ? asked : parts.findIndex(part => part.why));
};

if (sift) {
  addEventListener('click', event => {
    const node = event.target.closest?.('[data-part]');
    if (node) explain(+node.dataset.part);
  });
  text.addEventListener('input', () => pour(true));
  for (const sample of document.querySelectorAll('[data-sample]')) {
    sample.addEventListener('click', () => {
      text.value = SAMPLES[sample.dataset.sample];
      grains = [];
      pour(false);
    });
  }
}
new ResizeObserver(() => {
  if (net.clientWidth !== width) { fit(); place(); }
}).observe(net);
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', draw);
await document.fonts.ready;
if (sift) pour(false); else place();
