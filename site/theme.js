// The motion, the search, the tree that follows the page, and the theme, remembered in this browser only.
// The page works without any of it.
for (const box of document.querySelectorAll('input[name=theme]')) {
  try {
    if (localStorage.getItem('theme') === box.value) box.checked = true;
  } catch { /* storage is off: the default stays */ }
  box.addEventListener('change', () => {
    try { localStorage.setItem('theme', box.value); } catch { /* not remembered */ }
  });
}

if (document.querySelector('.palette')) {
  const palette = document.querySelector('.palette');
  const field = palette.querySelector('input');
  const rows = [...palette.querySelectorAll('li')];
  let at = 0;
  const plain = text => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
  const shown = () => rows.filter(r => !r.hidden);
  function mark(n) {
    const list = shown();
    at = list.length ? (n + list.length) % list.length : 0;
    rows.forEach(r => r.classList.toggle('on', r === list[at]));
    list[at]?.scrollIntoView({ block: 'nearest' });
  }
  function filter() {
    const words = plain(field.value).split(/\s+/);
    rows.forEach(r => { r.hidden = !words.every(w => plain(r.textContent).includes(w)); });
    palette.querySelector('p').hidden = shown().length > 0;
    mark(0);
  }
  function open() {
    if (palette.open) return;
    field.value = '';
    filter();
    palette.showModal();
    field.focus();
  }
  document.querySelector('.find.nojs').hidden = true;
  document.querySelector('.find.nojs').style.display = 'none';
  const button = document.querySelector('button.find');
  button.hidden = false;
  button.addEventListener('click', open);
  field.addEventListener('input', filter);
  palette.addEventListener('click', e => {
    if (e.target === palette) return palette.close();
    const link = e.target.closest('a');
    if (!link) return;
    if (link.dataset.theme) {
      e.preventDefault();
      document.getElementById('t-' + link.dataset.theme).click();
    }
    palette.close();
  });
  field.addEventListener('keydown', e => {
    if (e.key === 'ArrowDown') mark(at + 1);
    else if (e.key === 'ArrowUp') mark(at - 1);
    else if (e.key === 'Enter') shown()[at]?.querySelector('a').click();
    else return;
    e.preventDefault();
  });
  document.addEventListener('keydown', e => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); open(); }
  });

  const links = new Map([...document.querySelectorAll('.tree a')].map(a => [a.hash.slice(1), a]));
  function follow() {
    let here = 'welcome';
    for (const id of links.keys()) if (document.getElementById(id).getBoundingClientRect().top < innerHeight * 0.4) here = id;
    if (innerHeight + scrollY > document.body.scrollHeight - 4) here = [...links.keys()].pop();
    links.forEach((a, id) => {
      a.classList.toggle('here', id === here);
      if (id === here) a.setAttribute('aria-current', 'location'); else a.removeAttribute('aria-current');
    });
  }
  addEventListener('scroll', follow, { passive: true });
  follow();
}

// Motion: each scene's own scroll, from 0 to 1, for the style sheet. Off when less motion is asked for.
const still = matchMedia('(prefers-reduced-motion: reduce)');
const scenes = [...document.querySelectorAll('.scene')];
const shownAt = new Map();
let waiting = false;
function play() {
  waiting = false;
  if (still.matches) return;
  let moving = false;
  for (const scene of scenes) {
    const box = scene.getBoundingClientRect();
    const near = box.bottom > -50 && box.top < innerHeight + 50;
    scene.classList.toggle('near', near);
    const room = box.height - innerHeight + 100;
    const to = room > 0 ? Math.min(1, Math.max(0, (58 - box.top) / room)) : 1;
    // A wheel moves in steps: the scene glides to where it is, and is at once there when out of sight.
    const from = shownAt.get(scene) ?? to;
    const p = near && Math.abs(to - from) > 0.0008 ? from + (to - from) * 0.16 : to;
    moving ||= p !== to;
    if (p === shownAt.get(scene)) continue;
    shownAt.set(scene, p);
    scene.style.setProperty('--p', p.toFixed(4));
    if (scene.classList.contains('open')) scene.querySelector('.words').classList.toggle('off', p > 0.37);
  }
  if (moving) soon();
}
function soon() {
  if (!waiting) { waiting = true; requestAnimationFrame(play); }
}
document.querySelectorAll('.toml li').forEach((li, n) => li.style.setProperty('--n', n));
const seen = new IntersectionObserver(list => {
  for (const e of list) if (e.isIntersecting) { e.target.classList.add('in-view'); seen.unobserve(e.target); }
}, { rootMargin: '0px 0px -8% 0px' });
document.querySelectorAll('.ed').forEach(ed => seen.observe(ed));
function choose() {
  document.documentElement.classList.toggle('motion', !still.matches);
  if (still.matches) scenes.forEach(x => { x.style.removeProperty('--p'); shownAt.delete(x); });
  play();
}
still.addEventListener('change', choose);
addEventListener('scroll', soon, { passive: true });
addEventListener('resize', soon, { passive: true });
choose();
