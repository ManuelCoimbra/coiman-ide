// The site as a window: pages open as tabs without loading the window again, the dock and the search
// work as in the app, and the layout, the theme, the tabs and the tree's place are kept in this browser only.
// Every page is whole without this script.
const html = document.documentElement;
const root = new URL(document.querySelector('link[rel=home]').href);
const still = matchMedia('(prefers-reduced-motion: reduce)');
const wide = matchMedia('(min-width: 901px)');
const keep = (store, key, value) => { try { if (value === undefined) return JSON.parse(store.getItem(key)); store.setItem(key, JSON.stringify(value)); } catch { return null; } };

html.classList.toggle('motion', !still.matches);
still.addEventListener('change', () => html.classList.toggle('motion', !still.matches));

// Layout and theme: a radio button each in Settings, kept as data-layout and data-theme
const choices = { layout: ['l-', 'dock'], theme: ['t-', 'dark'] };
for (const [name, [id, first]] of Object.entries(choices)) {
  const value = html.dataset[name] || first;
  html.dataset[name] = value;
  const box = document.getElementById(id + value);
  if (box) box.checked = true;
}
document.addEventListener('change', e => {
  if (!(e.target.name in choices)) return;
  html.dataset[e.target.name] = e.target.value;
  try { localStorage.setItem(e.target.name, e.target.value); } catch { /* not kept */ }
});

// The project tree: shown or hidden from the dock, as in the app
const explorer = document.querySelector('[data-do=side]');
function side(hidden) {
  html.classList.toggle('noside', hidden);
  explorer.classList.toggle('on', !hidden && wide.matches);
}
side(keep(sessionStorage, 'noside') === true);
explorer.addEventListener('click', e => {
  if (!wide.matches) return;
  e.preventDefault();
  const hidden = !html.classList.contains('noside');
  keep(sessionStorage, 'noside', hidden);
  side(hidden);
});
wide.addEventListener('change', () => side(html.classList.contains('noside')));
for (const sheet of document.querySelectorAll('[popover]')) {
  sheet.addEventListener('toggle', e => {
    for (const b of document.querySelectorAll(`.dk[popovertarget="${sheet.id}"]`)) b.classList.toggle('on', e.newState === 'open');
  });
}
const closeSheets = () => document.querySelectorAll('[popover]').forEach(p => { try { p.hidePopover(); } catch { /* closed */ } });

// Tabs
const fileIcon = document.querySelector('.tab svg').outerHTML;
const closeIcon = '<svg class="i x" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7l10 10M17 7L7 17"/></svg>';
let tabs = keep(sessionStorage, 'tabs:' + root.pathname) || [];

function here() {
  const ed = document.querySelector('.ed');
  return { path: ed.dataset.path, name: ed.dataset.name, icon: ed.dataset.icon };
}
function drawTabs() {
  const now = here();
  if (!tabs.some(t => t.path === now.path)) tabs.push(now);
  keep(sessionStorage, 'tabs:' + root.pathname, tabs);
  const bar = document.querySelector('.tabs');
  const mode = bar.querySelector('.mode');
  bar.querySelectorAll('.tab').forEach(t => t.remove());
  for (const t of tabs) {
    const a = document.createElement('a');
    a.className = `tab closable f-${t.icon}` + (t.path === now.path ? ' on' : '');
    a.href = new URL(t.path === 'index.html' ? './' : t.path, root).href;
    a.setAttribute('role', 'listitem');
    if (t.path === now.path) a.setAttribute('aria-current', 'page');
    a.innerHTML = fileIcon + '<span></span>' + closeIcon;
    a.querySelector('span').textContent = t.name;
    a.querySelector('.x').addEventListener('click', e => { e.preventDefault(); e.stopPropagation(); shut(t.path); });
    a.addEventListener('auxclick', e => { if (e.button === 1) { e.preventDefault(); shut(t.path); } });
    bar.insertBefore(a, mode);
  }
  bar.querySelector('.on')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}
function shut(path) {
  const at = tabs.findIndex(t => t.path === path);
  tabs.splice(at, 1);
  if (path !== here().path) return drawTabs();
  const next = tabs[Math.min(at, tabs.length - 1)];
  go(new URL(next ? (next.path === 'index.html' ? './' : next.path) : './', root).href, true);
}

// Opening a page in its tab: the page is read from this site, and only its editor and outline are taken.
let loading = 0;
async function go(href, push) {
  const url = new URL(href, location.href);
  const n = ++loading;
  let page;
  try {
    const answer = await fetch(url.href.split('#')[0]);
    if (!answer.ok) throw new Error(answer.status);
    page = new DOMParser().parseFromString(await answer.text(), 'text/html');
  } catch {
    location.href = url.href;
    return;
  }
  if (n !== loading) return;
  const ed = page.querySelector('.ed');
  if (!ed) { location.href = url.href; return; }
  whole(page, url);
  if (push) history.pushState(null, '', url.href);
  const mine = document.querySelector('.ed');
  for (const k of ['path', 'name', 'icon', 'kind']) mine.dataset[k] = ed.dataset[k];
  for (const part of ['.mode', '.crumb', '.scroll']) mine.querySelector(part).replaceWith(document.adoptNode(ed.querySelector(part)));
  for (const part of ['.toc', '.tree']) document.querySelectorAll(part).forEach(t => { t.innerHTML = page.querySelector(part).innerHTML; });
  for (const a of document.querySelectorAll('a[hreflang]')) {
    const other = page.querySelector(`.status a[hreflang="${a.hreflang}"]`);
    if (other) a.href = other.href;
  }
  document.title = page.title;
  closeSheets();
  drawTabs();
  ready(url.hash);
}
function ready(hash) {
  const scroll = document.querySelector('.scroll');
  const target = hash && document.getElementById(decodeURIComponent(hash.slice(1)));
  if (target) target.scrollIntoView(); else scroll.scrollTop = 0;
  scroll.addEventListener('scroll', follow, { passive: true });
  document.querySelector('#outline .sh-file').textContent = here().name;
  follow();
  window.sampleEditor?.();
}

// Every link and picture by its whole address, so that it still leads where it should in another tab
function whole(doc, base) {
  for (const a of doc.querySelectorAll('a[href]')) if (!a.getAttribute('href').startsWith('#')) a.href = new URL(a.getAttribute('href'), base).href;
  for (const img of doc.querySelectorAll('img[src]')) img.src = new URL(img.getAttribute('src'), base).href;
}
whole(document, location.href);

// Links inside the site open in a tab; others go as usual.
document.addEventListener('click', e => {
  const a = e.target.closest('a[href]');
  if (!a || e.defaultPrevented || e.button !== 0 || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
  if (a.target || a.hasAttribute('download') || a.hreflang || a.closest('.palette')) return;
  const url = new URL(a.href);
  if (url.origin !== root.origin || !url.pathname.startsWith(root.pathname)) return;
  if (!/(\.html|\/)$/.test(url.pathname)) return;
  e.preventDefault();
  if (url.pathname === location.pathname && url.hash) {
    document.getElementById(decodeURIComponent(url.hash.slice(1)))?.scrollIntoView();
    history.replaceState(null, '', url.href);
    closeSheets();
    return;
  }
  if (url.pathname === location.pathname) { closeSheets(); return; }
  go(url.href, true);
});
addEventListener('popstate', () => go(location.href, false));

// The heading you are reading: in the path above the page and in the outline
function follow() {
  const scroll = document.querySelector('.scroll');
  const top = scroll.getBoundingClientRect().top + 40;
  let at = null;
  for (const h of scroll.querySelectorAll('h2[id], h3[id]')) {
    if (h.getBoundingClientRect().top < top) at = h; else break;
  }
  document.querySelector('.crumb .at').textContent = at ? at.textContent : '';
  for (const a of document.querySelectorAll('.toc a')) a.classList.toggle('here', !!at && a.hash === '#' + at.id);
}

// Search: pages, the documents' headings and features, the layouts and the themes
const palette = document.querySelector('.palette');
const field = palette.querySelector('input');
const list = palette.querySelector('ul');
let index = null;
let at = 0;
const plain = text => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
async function find() {
  if (!index) {
    try { index = await (await fetch(new URL('search.json', root))).json(); } catch { index = []; }
  }
  const words = plain(field.value).split(/\s+/).filter(Boolean);
  const hits = [];
  for (const [title, file, href] of index) {
    const text = plain(title + ' ' + file);
    if (words.every(w => text.includes(w))) hits.push([title, file, href]);
    if (hits.length >= 80) break;
  }
  list.innerHTML = '';
  for (const [title, file, href] of hits) {
    const li = document.createElement('li');
    const a = document.createElement('a');
    a.href = /^#(theme|layout)-/.test(href) ? href : new URL(href, root).href;
    a.innerHTML = '<span></span><small></small>';
    a.firstChild.textContent = title;
    a.lastChild.textContent = file;
    li.append(a);
    list.append(li);
  }
  palette.querySelector('p').hidden = hits.length > 0;
  mark(0);
}
function mark(n) {
  const rows = [...list.children];
  at = rows.length ? (n + rows.length) % rows.length : 0;
  rows.forEach((r, i) => r.classList.toggle('on', i === at));
  rows[at]?.scrollIntoView({ block: 'nearest' });
}
function search() {
  if (palette.open) return;
  closeSheets();
  field.value = '';
  find();
  palette.showModal();
  field.focus();
}
field.addEventListener('input', find);
field.addEventListener('keydown', e => {
  if (e.key === 'ArrowDown') mark(at + 1);
  else if (e.key === 'ArrowUp') mark(at - 1);
  else if (e.key === 'Enter') list.children[at]?.querySelector('a').click();
  else return;
  e.preventDefault();
});
palette.addEventListener('click', e => {
  if (e.target === palette) return palette.close();
  const a = e.target.closest('a');
  if (!a) return;
  e.preventDefault();
  palette.close();
  const href = a.getAttribute('href');
  const choice = href.match(/^#(theme|layout)-(.+)/);
  if (choice) {
    const box = document.getElementById(choices[choice[1]][0] + choice[2]);
    box.checked = true;
    box.dispatchEvent(new Event('change', { bubbles: true }));
  } else if (new URL(href).pathname === location.pathname) {
    const target = document.getElementById(decodeURIComponent(new URL(href).hash.slice(1)));
    target?.scrollIntoView();
    history.replaceState(null, '', href);
  } else go(href, true);
});
for (const b of document.querySelectorAll('button.find, [data-do=find]')) {
  b.hidden = false;
  b.addEventListener('click', search);
}
document.querySelector('.find.nojs').remove();
let shiftAt = 0;
document.addEventListener('keydown', e => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); search(); return; }
  if (e.key !== 'Shift') { shiftAt = 0; return; }
  if (e.repeat) return;
  const now = performance.now();
  if (now - shiftAt < 400) { shiftAt = 0; search(); } else shiftAt = now;
});

// Extensions: Zed's list, as it was when the site was put online (site/zed.py), read from the site itself
const xlist = document.querySelector('.xlist');
if (xlist) {
  const sheet = xlist.closest('[popover]');
  const box = sheet.querySelector('.x-find');
  const src = new URL(xlist.dataset.src, location.href).href;
  const number = new Intl.NumberFormat(html.lang);
  let all = null;
  const row = x => {
    const li = document.createElement('li');
    const a = document.createElement(x.repository ? 'a' : 'div');
    if (x.repository) { a.href = x.repository; a.target = '_blank'; a.rel = 'noopener noreferrer'; }
    const top = document.createElement('p');
    const name = document.createElement('b');
    name.textContent = x.name || x.id;
    const version = document.createElement('small');
    version.textContent = x.version ? 'v' + x.version : '';
    const count = document.createElement('small');
    count.className = 'x-dl';
    count.textContent = '↓ ' + number.format(x.download_count || 0);
    top.append(name, version, count);
    const about = document.createElement('span');
    about.textContent = x.description || '';
    const who = document.createElement('small');
    who.textContent = (x.authors || []).join(', ');
    a.append(top, about, who);
    li.append(a);
    return li;
  };
  const show = () => {
    const words = box.value.toLowerCase().split(/\s+/).filter(Boolean);
    const found = all.filter(x => words.every(w => x.text.includes(w)));
    const shown = found.slice(0, 60).map(row);
    if (!found.length) {
      const li = document.createElement('li');
      li.className = 'x-empty';
      li.textContent = xlist.dataset.none;
      shown.push(li);
    } else if (found.length > shown.length) {
      const li = document.createElement('li');
      li.className = 'x-empty';
      li.textContent = `+${number.format(found.length - shown.length)} ${xlist.dataset.more}`;
      shown.push(li);
    }
    xlist.replaceChildren(...shown);
  };
  sheet.addEventListener('toggle', async e => {
    if (e.newState !== 'open') return;
    if (all) { box.focus(); return; }
    try {
      const answer = await fetch(src);
      if (!answer.ok) throw new Error(answer.status);
      const data = await answer.json();
      all = data.extensions.map(x => ({ ...x, text: [x.id, x.name, x.description, ...(x.authors || [])].join(' ').toLowerCase() }));
      sheet.querySelector('.x-when').textContent = `${xlist.dataset.from} ${new Date(data.fetched).toLocaleDateString(html.lang, { dateStyle: 'long' })} · ${number.format(all.length)}`;
      box.disabled = false;
      box.addEventListener('input', show);
      show();
      box.focus();
    } catch {
      all = null;
      const li = document.createElement('li');
      li.className = 'x-empty';
      li.textContent = xlist.dataset.missing;
      xlist.replaceChildren(li);
    }
  });
}

// The page's parts before the site became a window, by their old addresses
const moved = { sample: 'file-undo.html', privacy: 'connections.html', safety: 'safety.html', features: 'features.html', download: 'install.html', roadmap: 'plan.html' };
const old = here().path === 'index.html' && moved[location.hash.slice(1)];
if (old) {
  history.replaceState(null, '', new URL(old, root).href);
  go(location.href, false);
}
drawTabs();
ready(location.hash);
