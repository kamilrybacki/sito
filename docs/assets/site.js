// Menu, search and copy buttons.
{
const root = document.documentElement;
const menu = document.querySelector('.menu');
menu?.addEventListener('click', () => {
  const open = root.classList.toggle('open');
  menu.setAttribute('aria-expanded', open);
  menu.textContent = open ? 'Close' : 'Menu';
});

for (const button of document.querySelectorAll('.code button')) {
  button.addEventListener('click', async () => {
    const code = button.parentElement.querySelector('code').cloneNode(true);
    // From an example, only the commands are worth copying.
    const commands = [...code.querySelectorAll('.cmd')].map(command => command.textContent);
    await navigator.clipboard.writeText(commands.length ? commands.join('\n') : code.textContent.trimEnd());
    button.textContent = 'Copied';
    setTimeout(() => button.textContent = 'Copy', 1500);
  });
}

// ---- which heading is being read
const here = [...document.querySelectorAll('.here a')];
if (here.length) {
  const heads = here.map(link => document.getElementById(decodeURIComponent(link.hash.slice(1))));
  const mark = () => {
    let current = 0;
    heads.forEach((head, index) => { if (head.getBoundingClientRect().top < 140) current = index; });
    here.forEach((link, index) => link.classList.toggle('on', index === current));
  };
  addEventListener('scroll', mark, {passive: true});
  mark();
}

// ---- search
const input = document.getElementById('find'), hits = document.getElementById('hits');
let index, chosen = -1;
const escape = text => text.replace(/[&<>"]/g, c => `&#${c.charCodeAt()};`);

const search = words => index
  .map(entry => {
    const heading = entry.heading.toLowerCase(), page = entry.page.toLowerCase(), text = entry.text.toLowerCase();
    let score = 0;
    for (const word of words) {
      const value = (heading.includes(word) ? 8 : 0) + (page.includes(word) ? 4 : 0) + Math.min(text.split(word).length - 1, 4);
      if (!value) return null;
      score += value;
    }
    return {entry, score};
  })
  .filter(Boolean).sort((a, b) => b.score - a.score).slice(0, 12);

const excerpt = (text, words) => {
  const at = Math.max(0, text.toLowerCase().indexOf(words[0]));
  const from = at < 40 ? 0 : text.lastIndexOf(' ', at - 30) + 1;
  const part = escape(text.slice(from, from + 120));
  const any = new RegExp(words.map(word => escape(word).replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|'), 'gi');
  return (from ? '… ' : '') + part.replace(any, '<mark>$&</mark>') + (from + 120 < text.length ? ' …' : '');
};

const choose = next => {
  const links = [...hits.querySelectorAll('a')];
  if (!links.length) return;
  chosen = (next + links.length) % links.length;
  links.forEach((link, index) => link.classList.toggle('on', index === chosen));
  links[chosen].scrollIntoView({block: 'nearest'});
};

const show = () => {
  const words = input.value.toLowerCase().split(/\s+/).filter(Boolean);
  chosen = -1;
  if (!words.length || !index) { hits.hidden = true; return; }
  const found = search(words);
  hits.innerHTML = found.length
    ? found.map(({entry}) => `<li><a href="${entry.link}"><b>${escape(entry.heading)}</b>${entry.heading === entry.page ? '' : ` in ${escape(entry.page)}`}<span>${excerpt(entry.text, words)}</span></a></li>`).join('')
    : '<li><p>Nothing found. Try a single word, such as “hook” or “weights”.</p></li>';
  const box = input.getBoundingClientRect();
  Object.assign(hits.style, {left: `${Math.min(box.left, innerWidth - hits.offsetWidth - 20)}px`, top: `${box.bottom}px`});
  hits.hidden = false;
};

if (input) {
  const look = async () => {
    index ??= await (await fetch('search.json')).json();
    show();
  };
  input.addEventListener('focus', look);
  input.addEventListener('input', look);
  input.addEventListener('keydown', event => {
    if (event.key === 'ArrowDown') { event.preventDefault(); choose(chosen + 1); }
    else if (event.key === 'ArrowUp') { event.preventDefault(); choose(chosen - 1); }
    else if (event.key === 'Enter') hits.querySelectorAll('a')[Math.max(chosen, 0)]?.click();
    else if (event.key === 'Escape') { input.value = ''; show(); }
  });
  document.addEventListener('click', event => {
    if (!event.target.closest('.find') || event.target.closest('.hits a')) hits.hidden = true;
  });
  document.addEventListener('keydown', event => {
    if (event.key === '/' && !/^(input|textarea)$/i.test(document.activeElement.tagName)) {
      event.preventDefault();
      if (menu && getComputedStyle(menu).display !== 'none' && !root.classList.contains('open')) menu.click();
      input.focus();
    }
  });
}
}

// ---- notes for words that sito uses in its own way: under the mouse, with the keyboard, or after a tap
{
const notes = document.getElementById('notes');
const shown = Object.assign(document.createElement('p'), {className: 'note-shown', hidden: true});
let owner, leaving;

const hide = () => { clearTimeout(leaving); shown.hidden = true; owner = null; };
const show = term => {
  clearTimeout(leaving);
  if (owner === term) return;
  owner = term;
  shown.innerHTML = document.getElementById(`note-${term.dataset.term}`).innerHTML;
  shown.hidden = false;
  // A word can go over two lines, so the first piece counts. Above it if there's room.
  const word = term.getClientRects()[0], note = shown.getBoundingClientRect();
  const left = Math.min(Math.max(16, word.left + word.width / 2 - note.width / 2), document.documentElement.clientWidth - note.width - 16);
  const top = word.top - note.height - 9;
  Object.assign(shown.style, {left: `${left}px`, top: `${top > 8 ? top : word.bottom + 9}px`});
};

if (notes) {
  document.body.append(shown);
  const at = event => event.target.closest?.('[data-term]');
  document.addEventListener('pointerover', event => {
    if (event.pointerType !== 'mouse') return;
    if (at(event)) show(at(event));
    // The way to the note itself has to be possible.
    else if (event.target.closest('.note-shown')) clearTimeout(leaving);
    else if (owner && owner !== document.activeElement) { clearTimeout(leaving); leaving = setTimeout(hide, 160); }
  });
  document.addEventListener('focusin', event => at(event) ? show(at(event)) : hide());
  document.addEventListener('click', event => {
    const term = at(event);
    if (term && !term.closest('a')) show(term);
    else if (!event.target.closest('.note-shown')) hide();
  });
  document.addEventListener('keydown', event => { if (event.key === 'Escape') hide(); });
  addEventListener('scroll', hide, {passive: true});
}
}
