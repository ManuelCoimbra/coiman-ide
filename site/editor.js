// The sample project's editor: a text area over coloured code, as in the app. Completion (Ctrl+Space
// or as you type), going to a definition (F12 or Ctrl+click), what a name is on hover, Problems and
// the Outline. Every file is in sample.json; what you change is kept in this browser only.
'use strict';
(() => {
  const KEYWORDS = ['as', 'break', 'const', 'continue', 'crate', 'else', 'enum', 'false', 'fn', 'for', 'if', 'impl', 'in', 'let', 'loop',
    'match', 'mod', 'move', 'mut', 'pub', 'ref', 'return', 'self', 'Self', 'static', 'struct', 'super', 'trait', 'true', 'type', 'use',
    'where', 'while', 'async', 'await', 'dyn'];
  const STD = [
    ['String', 'struct', 'std::string::String', 'A growable UTF-8 string.'],
    ['Vec', 'struct', 'std::vec::Vec<T>', 'A growable list.'],
    ['Option', 'enum', 'std::option::Option<T>', 'Some value, or None.'],
    ['Some', 'variant', 'Option::Some(T)', 'There is a value.'],
    ['None', 'variant', 'Option::None', 'There is no value.'],
    ['Result', 'enum', 'std::result::Result<T, E>', 'Ok or Err.'],
    ['Ok', 'variant', 'Result::Ok(T)', 'It worked.'],
    ['Err', 'variant', 'Result::Err(E)', 'It failed, with why.'],
    ['HashMap', 'struct', 'std::collections::HashMap<K, V>', 'Values by key.'],
    ['usize', 'type', 'usize', 'An unsigned size.'],
    ['bool', 'type', 'bool', 'true or false.'],
    ['str', 'type', 'str', 'A string slice.'],
    ['println!', 'macro', 'println!("{}", value)', 'Prints a line to standard output.'],
    ['format!', 'macro', 'format!("{}", value)', 'Writes a String.'],
    ['vec!', 'macro', 'vec![a, b, c]', 'A Vec of these values.'],
    ['assert!', 'macro', 'assert!(condition)', 'Panics if the condition is false.'],
    ['assert_eq!', 'macro', 'assert_eq!(left, right)', 'Panics if the two differ.'],
    ['todo!', 'macro', 'todo!()', 'Not written yet: panics.'],
  ];
  const METHODS = [
    ['len', 'fn len(&self) -> usize'], ['is_empty', 'fn is_empty(&self) -> bool'], ['push', 'fn push(&mut self, value: T)'],
    ['iter', 'fn iter(&self) -> Iter<T>'], ['map', 'fn map<B>(self, f: F) -> Map<Self, F>'], ['filter', 'fn filter<P>(self, predicate: P) -> Filter<Self, P>'],
    ['collect', 'fn collect<B>(self) -> B'], ['count', 'fn count(self) -> usize'], ['unwrap', 'fn unwrap(self) -> T'],
    ['unwrap_or', 'fn unwrap_or(self, default: T) -> T'], ['clone', 'fn clone(&self) -> Self'], ['to_string', 'fn to_string(&self) -> String'],
    ['trim', 'fn trim(&self) -> &str'], ['sort_by', 'fn sort_by<F>(&mut self, compare: F)'], ['get', 'fn get(&self, index: usize) -> Option<&T>'],
    ['get_mut', 'fn get_mut(&mut self, index: usize) -> Option<&mut T>'], ['cmp', 'fn cmp(&self, other: &Self) -> Ordering'],
  ];
  const TAB = '    ';
  const PAIRS = { '(': ')', '[': ']', '{': '}', '"': '"' };
  const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const keep = (key, value) => { try { if (value === undefined) return localStorage.getItem(key); if (value === null) localStorage.removeItem(key); else localStorage.setItem(key, value); } catch { return null; } };
  const pt = document.documentElement.lang.startsWith('pt');
  const say = (en, pt_) => (pt ? pt_ : en);

  let files = null; // the project as first written: {path: text}
  const text = path => keep('sample:' + path) ?? files[path];

  // Colours: Rust, TOML and Markdown, enough for the sample. Brackets by depth, as rainbow brackets.
  function colour(src, lang, marks) {
    const out = [];
    let depth = 0;
    const put = (cls, s, at) => {
      const m = marks.get(at);
      out.push(cls || m ? `<span class="${[cls, m].filter(Boolean).join(' ')}">${esc(s)}</span>` : esc(s));
    };
    const rules = {
      rs: /(\/\/[^\n]*)|("(?:[^"\\]|\\.)*"?)|('(?:[^'\\]|\\.)')|(#!?\[[^\]\n]*\]?)|\b([0-9][0-9_]*)\b|\b([a-z_][a-z0-9_]*!)|\b(fn|let|mut|pub|struct|enum|impl|use|mod|match|if|else|for|in|while|loop|return|self|Self|const|static|true|false|where|trait|type|as|crate|super|ref|move|dyn)\b|\b([A-Z][A-Za-z0-9_]*)\b|\b([a-z_][a-z0-9_]*)(?=\s*\()|([()[\]{}])/g,
      toml: /(#[^\n]*)|("(?:[^"\\]|\\.)*"?)|(\[[^\]\n]*\])|^([A-Za-z0-9_-]+)(?=\s*=)|\b([0-9][0-9_.]*)\b/gm,
      md: /(^#{1,6} [^\n]*)|(`[^`\n]*`)|(\*\*[^*\n]+\*\*)|(^- )/gm,
    };
    const names = {
      rs: ['rem', 'str', 'str', 'attr', 'num', 'mac', 'kw', 'ty', 'fn', null],
      toml: ['rem', 'str', 'kw', 'key', 'num'],
      md: ['kw', 'str', 'strong', 'num'],
    }[lang];
    const re = rules[lang];
    let at = 0;
    for (const m of src.matchAll(re)) {
      if (m.index > at) plain(src.slice(at, m.index), at);
      const k = m.slice(1).findIndex(g => g !== undefined);
      if (names[k] === null) {
        const open = '([{'.includes(m[0]);
        if (!open) depth = Math.max(0, depth - 1);
        put('b' + (depth % 3), m[0], m.index);
        if (open) depth++;
      } else put(names[k], m[0], m.index);
      at = m.index + m[0].length;
    }
    if (at < src.length) plain(src.slice(at), at);
    return out.join('') + '\n';
    function plain(s, from) {
      // Marks (a problem, the matching bracket) can fall on plain text too: split it there.
      let last = 0;
      for (let i = 0; i < s.length; i++) {
        if (marks.has(from + i)) {
          if (i > last) out.push(esc(s.slice(last, i)));
          put(null, s[i], from + i);
          last = i + 1;
        }
      }
      if (last < s.length) out.push(esc(s.slice(last)));
    }
  }

  // The project's names: functions, types, fields, variants and modules, with what they are and their doc comment.
  function symbols() {
    const found = [];
    for (const path of Object.keys(files)) {
      if (!path.endsWith('.rs')) continue;
      const lines = text(path).split('\n');
      let docs = [];
      lines.forEach((line, n) => {
        const doc = line.match(/^\s*\/\/\/ ?(.*)/);
        if (doc) { docs.push(doc[1]); return; }
        let m;
        const add = (name, kind, detail) => found.push({ name, kind, detail: detail.trim().replace(/\s*\{$/, ''), doc: docs.join(' '), path, line: n });
        if ((m = line.match(/^\s*(?:pub\s+)?fn\s+([a-z_][a-z0-9_]*)/))) add(m[1], 'fn', line);
        else if ((m = line.match(/^\s*(?:pub\s+)?(struct|enum|trait)\s+([A-Z]\w*)/))) add(m[2], m[1], line);
        else if ((m = line.match(/^\s*(?:pub\s+)?mod\s+(\w+)/))) add(m[1], 'mod', line);
        else if ((m = line.match(/^\s*pub\s+([a-z_]\w*)\s*:\s*(.+?),?$/))) add(m[1], 'field', `${m[1]}: ${m[2]}`);
        else if ((m = line.match(/^\s{4}([A-Z]\w*),$/))) add(m[1], 'variant', m[1]);
        if (!/^\s*#/.test(line)) docs = [];
      });
    }
    return found;
  }

  // Problems: brackets that don't pair, unwrap() that may panic, TODO notes.
  function problems(src, lang) {
    const out = [];
    if (lang !== 'rs') return out;
    const stack = [];
    const skip = /\/\/[^\n]*|"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)'/g;
    const clean = src.replace(skip, s => ' '.repeat(s.length));
    for (let i = 0; i < clean.length; i++) {
      const c = clean[i];
      if ('([{'.includes(c)) stack.push(i);
      else if (')]}'.includes(c)) {
        const open = stack.pop();
        if (open === undefined || PAIRS[clean[open]] !== c) {
          out.push({ at: i, len: 1, level: 'error', text: say(`This ${c} closes nothing`, `Este ${c} não fecha nada`) });
          if (open !== undefined) stack.push(open);
        }
      }
    }
    for (const open of stack) out.push({ at: open, len: 1, level: 'error', text: say(`This ${clean[open]} is never closed`, `Este ${clean[open]} nunca é fechado`) });
    for (const m of clean.matchAll(/\.unwrap\(\)/g)) out.push({ at: m.index + 1, len: 6, level: 'warning', text: say('unwrap() panics when there is no value: handle None', 'unwrap() entra em pânico se não houver valor: trate o None') });
    for (const m of src.matchAll(/\/\/\s*(TODO|FIXME)[^\n]*/g)) out.push({ at: m.index, len: m[0].length, level: 'info', text: m[0].replace(/^\/\/\s*/, '') });
    return out.sort((a, b) => a.at - b.at);
  }

  function start(box) {
    const path = box.dataset.file;
    const lang = box.dataset.lang;
    const ed = document.createElement('div');
    ed.className = 'cm';
    ed.innerHTML = '<div class="gut" aria-hidden="true"></div><div class="body"><div class="curline"></div><pre class="hl" aria-hidden="true"></pre>' +
      '<textarea spellcheck="false" autocapitalize="off" autocomplete="off" wrap="off"></textarea><ul class="pop" role="listbox" hidden></ul><div class="tip" hidden></div></div>';
    box.replaceChildren(ed);
    const area = ed.querySelector('textarea');
    const hl = ed.querySelector('.hl');
    const gut = ed.querySelector('.gut');
    const cur = ed.querySelector('.curline');
    const pop = ed.querySelector('.pop');
    const tip = ed.querySelector('.tip');
    area.setAttribute('aria-label', say(`Edit ${path}`, `Editar ${path}`));
    area.value = text(path);
    area.setSelectionRange(0, 0);
    const probe = document.createElement('span');
    probe.textContent = 'x'.repeat(100);
    probe.className = 'probe';
    ed.append(probe);
    const cw = () => probe.getBoundingClientRect().width / 100;
    const lh = () => parseFloat(getComputedStyle(area).lineHeight);

    const mode = document.querySelector('.ed .mode');
    const tab = document.querySelector('.tabs .tab.on span');
    let found = [];
    let items = [];
    let chosen = 0;

    function draw() {
      const src = area.value;
      found = problems(src, lang);
      const marks = new Map();
      for (const p of found) for (let i = 0; i < p.len; i++) marks.set(p.at + i, 'sq-' + p.level);
      const match = pairAt(src, area.selectionStart);
      if (match) for (const i of match) marks.set(i, [marks.get(i), 'pair'].filter(Boolean).join(' '));
      hl.innerHTML = colour(src, lang, marks);
      const lines = src.split('\n').length;
      gut.innerHTML = Array.from({ length: lines }, (_, i) => `<span>${i + 1}</span>`).join('');
      const longest = Math.max(...src.split('\n').map(l => l.length));
      area.style.height = hl.style.height = (lines + 1) * lh() + 'px';
      area.style.width = hl.style.width = `max(100%, ${(longest + 4) * cw()}px)`;
      const changed = src !== files[path];
      keep('sample:' + path, changed ? src : null);
      if (tab) tab.textContent = (changed ? '● ' : '') + tab.textContent.replace(/^● /, '');
      caret();
      fillProblems();
      fillOutline();
    }

    function caret() {
      const before = area.value.slice(0, area.selectionStart).split('\n');
      const line = before.length, col = before.at(-1).length + 1;
      cur.style.top = (line - 1) * lh() + 'px';
      const errors = found.filter(p => p.level === 'error').length, warnings = found.filter(p => p.level === 'warning').length;
      if (mode) mode.textContent = say(`Ln ${line}, Col ${col}`, `Ln ${line}, Col ${col}`) + ` · ${{ rs: 'Rust', toml: 'TOML', md: 'Markdown' }[lang]} · ${errors} ⨯ ${warnings} ⚠`;
    }

    // The bracket at or before the cursor, and its partner
    function pairAt(src, at) {
      for (const i of [at, at - 1]) {
        const c = src[i];
        if (!c || !'()[]{}'.includes(c)) continue;
        const open = '([{'.includes(c);
        const want = open ? PAIRS[c] : Object.keys(PAIRS).find(k => PAIRS[k] === c);
        let depth = 0;
        for (let j = i; open ? j < src.length : j >= 0; j += open ? 1 : -1) {
          if (src[j] === c) depth++;
          else if (src[j] === want && --depth === 0) return [i, j];
        }
      }
      return null;
    }

    function edit(from, to, insert, caretAt) {
      area.focus();
      area.setSelectionRange(from, to);
      // execCommand keeps the browser's own undo; setRangeText where it isn't there.
      if (!document.execCommand('insertText', false, insert)) area.setRangeText(insert, from, to, 'end');
      const at = caretAt ?? from + insert.length;
      area.setSelectionRange(at, at);
      draw();
    }
    const lineStart = at => area.value.lastIndexOf('\n', at - 1) + 1;
    const lineEnd = at => { const e = area.value.indexOf('\n', at); return e < 0 ? area.value.length : e; };
    const wordAt = at => {
      const s = area.value;
      let a = at, b = at;
      while (a > 0 && /\w/.test(s[a - 1])) a--;
      while (b < s.length && /\w/.test(s[b])) b++;
      return { word: s.slice(a, b), from: a, to: b };
    };

    // Completion
    function complete(force) {
      const at = area.selectionStart;
      const { word, from } = wordAt(at);
      const prefix = area.value.slice(from, at);
      const dot = area.value[from - 1] === '.';
      const path2 = area.value.slice(Math.max(0, from - 2), from) === '::';
      if (lang !== 'rs' || (!force && !prefix && !dot)) return hide();
      const syms = symbols();
      let all;
      if (dot) {
        all = [...syms.filter(s => s.kind === 'fn' && /&(mut )?self/.test(s.detail)).map(s => ({ label: s.name, kind: 'method', detail: s.detail, doc: s.doc, insert: s.name + '()' })),
          ...syms.filter(s => s.kind === 'field').map(s => ({ label: s.name, kind: 'field', detail: s.detail, doc: s.doc, insert: s.name })),
          ...METHODS.map(([n, d]) => ({ label: n, kind: 'method', detail: d, insert: n + '()' }))];
      } else if (path2) {
        all = [...syms.filter(s => s.kind === 'variant' || (s.kind === 'fn' && !/self/.test(s.detail))).map(s => ({ label: s.name, kind: s.kind, detail: s.detail, doc: s.doc, insert: s.kind === 'fn' ? s.name + '()' : s.name }))];
      } else {
        const locals = [...new Set([...area.value.matchAll(/\blet\s+(?:mut\s+)?([a-z_]\w*)/g)].map(m => m[1]))].map(n => ({ label: n, kind: 'variable', detail: 'let ' + n }));
        all = [...locals,
          ...syms.filter(s => s.kind !== 'field' && s.kind !== 'variant').map(s => ({ label: s.name, kind: s.kind, detail: s.detail, doc: s.doc, insert: s.kind === 'fn' ? s.name + '()' : s.name })),
          ...STD.map(([n, k, d, doc]) => ({ label: n, kind: k, detail: d, doc, insert: k === 'macro' ? n + (n === 'vec!' ? '[]' : '()') : n })),
          ...KEYWORDS.map(k => ({ label: k, kind: 'keyword', detail: say('keyword', 'palavra-chave') }))];
      }
      const seen = new Set();
      const want = prefix.toLowerCase();
      const fits = label => { let i = 0; for (const c of label.toLowerCase()) if (c === want[i]) i++; return i === want.length; };
      items = all.filter(c => !seen.has(c.label) && seen.add(c.label) && c.label !== prefix && fits(c.label))
        .sort((a, b) => (b.label.toLowerCase().startsWith(want) - a.label.toLowerCase().startsWith(want)) || a.label.localeCompare(b.label))
        .slice(0, 12);
      if (!items.length) return hide();
      chosen = 0;
      pop.innerHTML = items.map((c, i) => `<li role="option" data-i="${i}"><i class="k-${c.kind}">${c.kind[0].toUpperCase()}</i><b>${esc(c.label)}</b><small>${esc(c.detail || '')}</small></li>`).join('');
      const before = area.value.slice(0, from).split('\n');
      pop.style.left = before.at(-1).length * cw() + 'px';
      pop.style.top = before.length * lh() + 2 + 'px';
      pop.hidden = false;
      mark(0);
    }
    function mark(i) {
      chosen = (i + items.length) % items.length;
      [...pop.children].forEach((li, n) => li.classList.toggle('on', n === chosen));
      pop.children[chosen].scrollIntoView({ block: 'nearest' });
      const c = items[chosen];
      tip.hidden = !c.doc;
      if (c.doc) {
        tip.innerHTML = `<code>${esc(c.detail)}</code><p>${esc(c.doc)}</p>`;
        tip.style.left = parseFloat(pop.style.left) + pop.offsetWidth + 6 + 'px';
        tip.style.top = pop.style.top;
      }
    }
    function accept() {
      const c = items[chosen];
      const { from, to } = wordAt(area.selectionStart);
      const insert = c.insert || c.label;
      const inside = insert.endsWith('()') || insert.endsWith('[]') ? insert.length - 1 : insert.length;
      hide();
      edit(from, to, insert, from + inside);
    }
    function hide() { pop.hidden = true; tip.hidden = true; items = []; }

    // Going to a definition, here or in another file of the sample
    function define(at) {
      const { word } = wordAt(at);
      const sym = symbols().filter(s => s.name === word).sort((a, b) => (a.kind === 'field') - (b.kind === 'field'))[0];
      if (!sym) return note(say(`No definition found for ${word || 'this'}`, `Nenhuma definição para ${word || 'isto'}`));
      if (sym.path === path) return jump(sym.line);
      keep('sample:jump', JSON.stringify({ path: sym.path, line: sym.line }));
      const a = document.createElement('a');
      // The sample's pages sit side by side: src/task.rs is src-task-rs.html
      a.href = new URL(sym.path.replace(/[/.]/g, '-') + '.html', location.href).href;
      document.body.append(a);
      a.click();
      a.remove();
    }
    function jump(line) {
      const lines = area.value.split('\n');
      const at = lines.slice(0, line).reduce((n, l) => n + l.length + 1, 0) + (lines[line].match(/^\s*/)[0].length);
      area.focus();
      area.setSelectionRange(at, at);
      const scroll = ed.closest('.scroll');
      if (scroll) scroll.scrollTop = Math.max(0, line * lh() - scroll.clientHeight / 3);
      draw();
    }
    function note(msg) {
      tip.innerHTML = `<p>${esc(msg)}</p>`;
      const before = area.value.slice(0, area.selectionStart).split('\n');
      tip.style.left = before.at(-1).length * cw() + 'px';
      tip.style.top = before.length * lh() + 2 + 'px';
      tip.hidden = false;
      setTimeout(() => { if (!items.length) tip.hidden = true; }, 1800);
    }

    // Problems and Outline, in the dock's sheets and the side bar
    function fillProblems() {
      const sheet = document.querySelector('#problems');
      if (!sheet) return;
      let list = sheet.querySelector('.plist');
      if (!list) { list = document.createElement('ul'); list.className = 'menu plist'; sheet.querySelector('.sh-head').after(list); }
      const head = sheet.querySelector('.sh-head span');
      head.dataset.was ??= head.textContent;
      head.textContent = found.length ? say(`${found.length} in ${path}`, `${found.length} em ${path}`) : say(`None in ${path}`, `Nenhum em ${path}`);
      list.innerHTML = found.map((p, i) => {
        const line = area.value.slice(0, p.at).split('\n').length;
        return `<li><a href="#" data-p="${i}"><i class="lv lv-${p.level}">${{ error: '⨯', warning: '⚠', info: 'i' }[p.level]}</i><span>${esc(p.text)}</span><small>${say('Ln', 'Ln')} ${line}</small></a></li>`;
      }).join('');
      document.querySelectorAll('.dk[popovertarget=problems]').forEach(b => b.dataset.count = found.filter(p => p.level !== 'info').length || '');
    }
    function fillOutline() {
      const syms = symbols().filter(s => s.path === path && s.kind !== 'field' && s.kind !== 'variant');
      const html = syms.length ? '<ul>' + syms.map(s => `<li class="o2"><a href="#" data-line="${s.line}"><i class="k-${s.kind}">${s.kind[0].toUpperCase()}</i>${esc(s.name)}</a></li>`).join('') + '</ul>'
        : `<p class="none">${say('No symbols in this file', 'Sem símbolos neste ficheiro')}</p>`;
      document.querySelectorAll('.toc').forEach(t => { t.innerHTML = html; t.classList.add('syms'); });
    }
    document.addEventListener('click', e => {
      const p = e.target.closest('.plist a[data-p]');
      const o = e.target.closest('.toc.syms a[data-line]');
      if (!p && !o) return;
      e.preventDefault();
      e.stopPropagation();
      if (p) {
        const at = found[+p.dataset.p].at;
        jump(area.value.slice(0, at).split('\n').length - 1);
        document.getElementById('problems')?.hidePopover?.();
      } else jump(+o.dataset.line);
    }, true);

    // Keys, as in the app
    area.addEventListener('keydown', e => {
      const s = area.value, a = area.selectionStart, b = area.selectionEnd;
      const ctrl = e.ctrlKey || e.metaKey;
      if (!pop.hidden) {
        if (e.key === 'ArrowDown') { e.preventDefault(); return mark(chosen + 1); }
        if (e.key === 'ArrowUp') { e.preventDefault(); return mark(chosen - 1); }
        if (e.key === 'Enter' || e.key === 'Tab') { e.preventDefault(); return accept(); }
        if (e.key === 'Escape') { e.preventDefault(); return hide(); }
      }
      if (ctrl && e.key === ' ') { e.preventDefault(); return complete(true); }
      if (e.key === 'F12' || (ctrl && e.key === 'b')) { e.preventDefault(); return define(a); }
      if (ctrl && e.key === 's') { e.preventDefault(); return note(say('Kept in this browser. In the app, Ctrl+S writes the file.', 'Guardado neste navegador. Na aplicação, Ctrl+S grava o ficheiro.')); }
      if (ctrl && e.key === '/') {
        e.preventDefault();
        const mark_ = lang === 'toml' ? '# ' : lang === 'rs' ? '// ' : null;
        if (!mark_) return;
        const from = lineStart(a), to = lineEnd(b);
        const lines = s.slice(from, to).split('\n');
        const off = lines.every(l => !l.trim() || l.trimStart().startsWith(mark_.trim()));
        const out = lines.map(l => !l.trim() ? l : off ? l.replace(new RegExp('^(\\s*)' + mark_.trim().replace(/[/#]/g, '\\$&') + ' ?'), '$1') : l.replace(/^(\s*)/, '$1' + mark_)).join('\n');
        return edit(from, to, out, from + out.length);
      }
      if (e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
        e.preventDefault();
        const from = lineStart(a), to = lineEnd(b);
        const up = e.key === 'ArrowUp';
        if (up ? from === 0 : to === s.length) return;
        const block = s.slice(from, to);
        const col = a - from;
        if (up) {
          const pf = lineStart(from - 1);
          const prev = s.slice(pf, from - 1);
          edit(pf, to, block + '\n' + prev, pf + col);
        } else {
          const ne = lineEnd(to + 1);
          const next = s.slice(to + 1, ne);
          edit(from, ne, next + '\n' + block, from + next.length + 1 + col);
        }
        return;
      }
      if (e.key === 'Tab') {
        e.preventDefault();
        if (e.shiftKey) {
          const from = lineStart(a);
          const n = s.slice(from).match(/^ {1,4}/)?.[0].length || 0;
          return n && edit(from, from + n, '', Math.max(from, a - n));
        }
        return edit(a, b, TAB);
      }
      if (e.key === 'Enter' && !ctrl) {
        e.preventDefault();
        const indent = s.slice(lineStart(a), a).match(/^\s*/)[0];
        const opens = /[{([]\s*$/.test(s.slice(lineStart(a), a));
        if (opens && ')]}'.includes(s[a]) && PAIRS[s[a - 1]] === s[a]) return edit(a, b, '\n' + indent + TAB + '\n' + indent, a + 1 + indent.length + TAB.length);
        return edit(a, b, '\n' + indent + (opens ? TAB : ''));
      }
      if (e.key === 'Backspace' && a === b && a > 0 && PAIRS[s[a - 1]] === s[a]) { e.preventDefault(); return edit(a - 1, a + 1, ''); }
      if (!ctrl && !e.altKey && e.key.length === 1) {
        if (')]}"'.includes(e.key) && s[a] === e.key && a === b) { e.preventDefault(); area.setSelectionRange(a + 1, a + 1); return draw(); }
        if (PAIRS[e.key] && lang === 'rs' && (e.key !== '"' || !/\w/.test(s[a - 1] || ''))) {
          e.preventDefault();
          return edit(a, b, e.key + s.slice(a, b) + PAIRS[e.key], a + 1 + (b - a));
        }
      }
    });
    area.addEventListener('input', () => { draw(); complete(false); });
    area.addEventListener('click', e => {
      hide();
      if (e.ctrlKey || e.metaKey) define(area.selectionStart);
      draw();
    });
    area.addEventListener('keyup', e => { if (e.key.startsWith('Arrow') || e.key === 'Home' || e.key === 'End') draw(); });
    area.addEventListener('blur', () => setTimeout(hide, 150));
    pop.addEventListener('mousedown', e => { const li = e.target.closest('li'); if (li) { e.preventDefault(); chosen = +li.dataset.i; accept(); } });

    // What a name is, when the pointer rests on it
    let rest = 0;
    area.addEventListener('mousemove', e => {
      clearTimeout(rest);
      if (!pop.hidden) return;
      rest = setTimeout(() => {
        const r = area.getBoundingClientRect();
        const line = Math.floor((e.clientY - r.top) / lh()), col = Math.floor((e.clientX - r.left) / cw());
        const row = area.value.split('\n')[line];
        if (row === undefined || col >= row.length) return (tip.hidden = true);
        const at = area.value.split('\n').slice(0, line).reduce((n, l) => n + l.length + 1, 0) + col;
        const { word } = wordAt(at);
        const sym = symbols().find(s => s.name === word) || STD.map(([n, k, d, doc]) => ({ name: n.replace('!', ''), detail: d, doc })).find(s => s.name === word);
        const issue = found.find(p => at >= p.at && at < p.at + p.len);
        if (!sym && !issue) return (tip.hidden = true);
        tip.innerHTML = (issue ? `<p class="lv-${issue.level}">${esc(issue.text)}</p>` : '') + (sym ? `<code>${esc(sym.detail)}</code>${sym.doc ? `<p>${esc(sym.doc)}</p>` : ''}` + (sym.path ? `<small>${esc(sym.path)}:${sym.line + 1} · F12</small>` : '') : '');
        tip.style.left = col * cw() + 'px';
        tip.style.top = (line + 1) * lh() + 2 + 'px';
        tip.hidden = false;
      }, 450);
    });
    area.addEventListener('mouseleave', () => { clearTimeout(rest); if (pop.hidden) tip.hidden = true; });

    // Reset, in the path above the code
    const crumb = document.querySelector('.ed .crumb');
    if (crumb && !crumb.querySelector('.reset')) {
      const reset = document.createElement('button');
      reset.type = 'button';
      reset.className = 'reset';
      reset.textContent = say('Reset sample', 'Repor o exemplo');
      reset.title = say('Put every file of the sample back as it was', 'Repor todos os ficheiros do exemplo como estavam');
      reset.addEventListener('click', () => {
        for (const p of Object.keys(files)) keep('sample:' + p, null);
        area.value = files[path];
        draw();
      });
      crumb.append(reset);
    }

    draw();
    const pending = keep('sample:jump');
    if (pending) {
      const j = JSON.parse(pending);
      keep('sample:jump', null);
      if (j.path === path) jump(j.line);
    }
  }

  // Called by site.js each time a page opens in the editor
  window.sampleEditor = async () => {
    const box = document.querySelector('.ed .sample');
    if (!box) {
      document.querySelectorAll('.dk[popovertarget=problems]').forEach(b => { delete b.dataset.count; });
      document.querySelector('#problems .plist')?.remove();
      const head = document.querySelector('#problems .sh-head span[data-was]');
      if (head) { head.textContent = head.dataset.was; delete head.dataset.was; }
      return;
    }
    if (!files) {
      try { files = await (await fetch(new URL(box.dataset.src, location.href))).json(); } catch { return; }
    }
    start(box);
  };
})();
