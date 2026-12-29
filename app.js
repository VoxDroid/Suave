// The frame, the panels and the dock of this page. Everything moves by springs, and nothing runs while nothing moves.
'use strict';
(function () {
  const { at, soften, outline, Spring, smooth, lerp } = window.Liquid;
  const root = document.documentElement;
  const $ = id => document.getElementById(id);
  const all = (q, from) => Array.from((from || document).querySelectorAll(q));
  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  const light = matchMedia('(prefers-color-scheme: light)');
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const GH = 'https://github.com/VoxDroid/Suave';

  // As in src/shell.rs.
  const BAR = 44, SHAPE = 23, SMALL = 34, TOUCH = 46, GAP = 10;

  const frame = $('frame'), svg = $('frame-svg'), frost = $('frost');
  const shades = all('.shade', svg), body = svg.querySelector('.body'), rim = svg.querySelector('.rim');
  const pill = $('pill'), sliders = $('sliders'), mark = $('mark'), dockSearch = $('d-search');
  const dock = $('dock'), icons = Array.from(dock.children), bud = $('bud'), nub = $('nub');
  const query = $('query'), results = $('results'), said = $('said');

  let W = 0, H = 0, side = 10, icon = 44, dockH = 66;
  const S = {
    in: new Spring(0, 13, 0.002),
    pw: new Spring(150, SHAPE), pd: new Spring(0, SHAPE),
    qw: new Spring(80, SHAPE), qd: new Spring(0, SHAPE),
    sw: new Spring(300, SHAPE), sd: new Spring(0, SHAPE),
    dw: new Spring(300, SHAPE), dd: new Spring(0, SHAPE),
    bx: new Spring(0, SMALL), bwid: new Spring(60, SMALL), bh: new Spring(0, SMALL),
    film: new Spring(11, 9, 0.02)
  };
  const grow = icons.map(() => new Spring(1, TOUCH, 0.002));
  const springs = Object.values(S).concat(grow);

  const panels = {
    home: { el: $('home'), inner: $('home-inner'), triggers: [pill] },
    quick: { el: $('quick'), inner: $('quick-inner'), triggers: [sliders] },
    start: { el: $('start'), inner: $('start-inner'), triggers: [mark, dockSearch] }
  };

  let open = null;      // which panel is out
  let how = null;       // 'rest': the pointer asked for it and may take it back; 'click': it stays
  let over = null;      // the trigger the pointer rests on
  let opener = null;    // where the focus goes back to
  let tucked = false;   // the dock has flowed back into the edge
  let entered = false;  // the dock has swelled out for the first time
  let hovered = -1;     // the dock icon under the pointer or the focus
  let raf = 0, last = 0;

  // ---- Drawing --------------------------------------------------------------------------------------------------

  const said_ = new WeakMap();
  function attr(el, name, value) {
    let m = said_.get(el);
    if (!m) said_.set(el, m = {});
    if (m[name] !== value) el.setAttribute(name, m[name] = value);
  }
  function style(el, name, value) {
    if (el.style[name] !== value) el.style[name] = value;
  }

  // Laid out once and scaled with the panel, and seen only once there is something for them to stand on.
  function contents(p, deep, wide, origin) {
    const q = Math.min(deep, wide, 1);
    const seen = smooth((q - 0.6) / 0.38);
    style(p.inner, 'opacity', seen.toFixed(3));
    style(p.inner, 'transform', q >= 0.999 ? 'none' : `scale(${Math.max(q, 0.6).toFixed(4)})`);
    style(p.el, 'visibility', seen > 0.001 || open === origin ? 'visible' : 'hidden');
    return seen;
  }

  function render() {
    const flow = smooth(S.in.x);
    const share = clamp(S.sd.x / 80, 0, 1);
    const dockW = lerp(S.dw.x, S.sw.x, share);
    const dockD = Math.max(S.sd.x, S.dd.x) * flow;
    const up = share > 0.01 ? 0 : S.bh.x;
    const shape = {
      w: W, h: H, bar: BAR * flow, side: side * flow,
      pill: [S.pw.x, S.pd.x],
      quick: [S.qw.x, S.qd.x],
      dock: [dockW, dockD],
      bud: [S.bx.x - S.bwid.x / 2, S.bx.x + S.bwid.x / 2, up]
    };
    const corners = outline(shape);
    // A panel as wide as a small screen runs into the sides of the frame and becomes one with them.
    const l = shape.side, r = W - shape.side;
    corners.forEach(c => { c.x = clamp(c.x, l, r); });
    const inner = soften(corners);
    attr(body, 'd', `M-40 -40H${W + 40}V${H + 40}H-40Z${inner}`);
    shades.forEach(s => attr(s, 'd', inner));
    attr(rim, 'd', inner);
    if (root.dataset.material === 'glass') style(frost, 'clipPath', `path(evenodd, "M0 0H${W}V${H}H0Z${inner}")`);

    const of = (p, d, w, name) => contents(p, d / (p.inner.offsetHeight || 300), w / (p.el.offsetWidth || 400), name);
    const seen = of(panels.home, S.pd.x, S.pw.x, 'home');
    style(pill, 'opacity', String(flow.toFixed(3)));
    pill.style.setProperty('--rest', (1 - seen).toFixed(3));
    of(panels.quick, S.qd.x, S.qw.x, 'quick');
    of(panels.start, S.sd.x, S.sw.x, 'start');

    // The dock: what grows under the pointer pushes its neighbours.
    const extra = grow.map(g => (g.x - 1) * icon);
    const total = extra.reduce((a, b) => a + b, 0);
    let before = 0;
    const there = clamp(dockD / dockH, 0, 1);
    const shown = smooth((there - 0.5) * 2) * (1 - clamp(share * 2, 0, 1));
    icons.forEach((el, i) => {
      const x = (i - (icons.length - 1) / 2) * (icon + GAP) + before + extra[i] / 2 - total / 2;
      before += extra[i];
      style(el, 'transform', `translate(${x.toFixed(2)}px, ${((1 - there) * 30).toFixed(2)}px) scale(${grow[i].x.toFixed(3)})`);
      style(el, 'opacity', shown.toFixed(3));
    });
    style(dock, 'pointerEvents', shown > 0.5 ? '' : 'none');
    icons.forEach(el => style(el, 'pointerEvents', shown > 0.5 ? '' : 'none'));
    style(bud, 'opacity', (smooth(S.bh.x / 34 * 1.6 - 0.6) * shown).toFixed(3));
    style(bud, 'left', `${S.bx.x.toFixed(1)}px`);
    style(nub, 'visibility', tucked && share < 0.01 ? 'visible' : 'hidden');

    const k = clamp(Math.round(S.film.x), 0, 11);
    style(film, 'transform', `translateY(${(-k * 100 / 12).toFixed(4)}%)`);
  }

  // ---- Time -----------------------------------------------------------------------------------------------------

  function tick(now) {
    raf = 0;
    const dt = last ? Math.min((now - last) / 1000, 0.05) : 1 / 60;
    last = now;
    springs.forEach(s => s.step(dt));
    const singing = music(dt);
    render();
    if (singing || springs.some(s => s.moving())) raf = requestAnimationFrame(tick);
    else last = 0;
  }
  function wake() {
    if (reduce.matches) {
      springs.forEach(s => s.set(s.goal));
      render();
    }
    if (!raf && !document.hidden && (!reduce.matches || singingNow())) raf = requestAnimationFrame(tick);
  }

  // ---- Where everything belongs ---------------------------------------------------------------------------------

  function dockWide() {
    return icons.length * (icon + GAP) - GAP + 32 + grow.reduce((a, g) => a + (g.goal - 1) * icon, 0);
  }
  function settle() {
    const { home, quick, start } = panels;
    if (open === 'home') {
      S.pw.go(home.el.offsetWidth);
      S.pd.go(home.inner.offsetHeight);
    } else {
      S.pw.go(pill.offsetWidth + 24);
      S.pd.go(over === pill && !open ? 7 : 0);
    }
    if (open === 'quick') {
      S.qw.go(quick.el.offsetWidth);
      S.qd.go(quick.inner.offsetHeight);
    } else {
      S.qw.go(open === null && over === sliders ? 92 : 80);
      S.qd.go(open === null && over === sliders ? 7 : 0);
    }
    if (open === 'start') {
      S.sw.go(start.el.offsetWidth);
      S.sd.go(start.inner.offsetHeight);
    } else {
      S.sw.go(dockWide());
      S.sd.go(0);
    }
    S.dw.go(tucked ? 130 : dockWide());
    S.dd.go(!entered ? 0 : tucked ? 12 : dockH);
    if (hovered < 0 || tucked || open === 'start') S.bh.go(0);
    wake();
  }

  function measure() {
    W = frame.clientWidth;
    H = frame.clientHeight;
    side = parseFloat(getComputedStyle(root).getPropertyValue('--side')) || 10;
    icon = W <= 340 ? 36 : W <= 420 ? 40 : 44;
    dockH = icon + 22;
  }

  // ---- Panels ---------------------------------------------------------------------------------------------------

  function show(name, by) {
    if (open === name) {
      if (by === 'click') how = 'click';
      return;
    }
    open = name;
    how = name ? by : null;
    for (const [key, p] of Object.entries(panels)) {
      p.el.inert = key !== name;
      p.triggers.forEach(t => t.setAttribute('aria-expanded', String(key === name)));
    }
    if (name) panels[name].el.style.visibility = 'visible';
    dock.inert = name === 'start';
    query.setAttribute('aria-expanded', String(name === 'start'));
    if (name) hovered = -1;
    if (name === 'home') {
      playing = !reduce.matches;
      shownPlaying();
    }
    tuck();
    settle();
  }
  function close(back) {
    const was = open;
    if (!was) return;
    // The focus must not stay in what goes away.
    const held = panels[was].el.contains(document.activeElement);
    show(null);
    if ((back || held) && opener) opener.focus({ preventScroll: true });
    opener = null;
  }
  const inside = node => open && node instanceof Node && (panels[open].el.contains(node) || panels[open].triggers.some(t => t.contains(node)));

  let opening = 0, closing = 0;
  function stay() {
    clearTimeout(closing);
  }
  function leave(e) {
    if (e.pointerType !== 'mouse') return;
    clearTimeout(closing);
    closing = setTimeout(() => { if (how === 'rest') close(); }, 340);
  }

  for (const [name, button] of [['home', pill], ['quick', sliders]]) {
    button.addEventListener('pointerenter', e => {
      if (e.pointerType !== 'mouse') return;
      stay();
      over = button;
      clearTimeout(opening);
      // The edge gives a little at once, and swells when the pointer rests.
      opening = setTimeout(() => show(name, 'rest'), 260);
      settle();
    });
    button.addEventListener('pointerleave', e => {
      if (e.pointerType !== 'mouse') return;
      clearTimeout(opening);
      over = null;
      leave(e);
      settle();
    });
    button.addEventListener('click', e => {
      clearTimeout(opening);
      stay();
      if (open === name && how === 'click') return close(true);
      opener = button;
      show(name, 'click');
      // By keyboard the focus goes in with it.
      if (e.detail === 0) {
        const first = name === 'home' ? $('play') : panels.quick.el.querySelector('[aria-checked="true"]');
        if (first) first.focus({ preventScroll: true });
      }
    });
  }
  for (const p of Object.values(panels)) {
    p.el.addEventListener('pointerenter', stay);
    p.el.addEventListener('pointerleave', leave);
    p.el.addEventListener('pointerdown', () => { how = 'click'; });
  }

  document.addEventListener('pointerdown', e => {
    if (open && !inside(e.target)) close();
  });
  document.addEventListener('focusin', e => {
    if (open && !inside(e.target)) show(null);
    if (dock.contains(e.target) || e.target === nub) tuck();
  });
  document.addEventListener('keydown', e => {
    if (e.key === 'Escape') {
      if (open) {
        e.preventDefault();
        close(true);
      }
      return;
    }
    const typing = e.target.matches && e.target.matches('input, textarea, select');
    const slash = e.key === '/' && !e.ctrlKey && !e.metaKey && !e.altKey && !typing;
    const k = e.key.toLowerCase() === 'k' && (e.ctrlKey || e.metaKey) && !e.altKey;
    if (slash || k) {
      e.preventDefault();
      openSearch(document.activeElement === document.body ? mark : document.activeElement);
    }
  });

  // Out of a panel by Tab: on to what comes after the button that opened it.
  for (const p of Object.values(panels)) {
    p.el.addEventListener('focusout', e => {
      if (open && panels[open] === p && e.relatedTarget && !inside(e.relatedTarget)) show(null);
    });
  }

  // ---- Search ---------------------------------------------------------------------------------------------------

  const ITEMS = [
    ['Install', '#top', 'i-copy', 'download setup powershell get undo'],
    ['One shape', '#shape', 'i-shape', 'bar panel liquid quick settings notifications parts'],
    ['Search', '#search', 'i-search', 'start menu sums files apps'],
    ['Home panel', '#panel', 'i-home', 'music calendar month todo to do timer stopwatch'],
    ['Dock', '#docked', 'i-dock', 'taskbar pin windows previews tray icons'],
    ['Resources and power', '#busy', 'i-desks', 'processor memory graphics network battery task manager weather'],
    ['All desktops', '#desktops', 'i-desks', 'virtual overview win tab'],
    ['Make it yours', '#yours', 'i-sliders', 'settings looks themes glass colour wallpaper'],
    ['Shortcuts', '#keys', 'i-keys', 'keyboard hotkeys alt tab colour picker session update'],
    ['Light', '#light', 'i-light', 'memory processor cpu ram size numbers speed'],
    ['Your taskbar', '#safe', 'i-shield', 'safe remove uninstall guard network privacy'],
    ['Questions', '#questions', 'i-ask', 'faq signed warning arm windows screens reader cost'],
    ['What comes next', '#next', 'i-next', 'plans roadmap'],
    ['Documentation', GH + '/tree/main/docs', 'i-code', 'docs guide design'],
    ['Releases', GH + '/releases', 'i-code', 'download exe version changes'],
    ['Source', GH, 'i-code', 'github code licence gpl issues']
  ].map(([name, href, sign, words]) => ({ name, href, sign, words }));

  // Sums as in the search of Suave: + - * / ^ %, brackets, "20% of 340", "340 + 20%", a few functions.
  function sum(text) {
    const src = text.trim().replace(/=+$/, '').toLowerCase().replace(/[×]/g, '*').replace(/÷/g, '/').replace(/−/g, '-')
      .replace(/(\d)\s*x\s*(?=[\d(])/g, '$1*').replace(/(\d),(?=\d{3}(\D|$))/g, '$1').replace(/(\d),(?=\d)/g, '$1.');
    if (!src || src.length > 200) return null;
    const parts = src.match(/\d+(\.\d*)?|\.\d+|[a-z]+|\S/g) || [];
    const fun = {
      sqrt: Math.sqrt, sin: v => Math.sin(v * Math.PI / 180), cos: v => Math.cos(v * Math.PI / 180),
      tan: v => Math.tan(v * Math.PI / 180), ln: Math.log, log: Math.log10, abs: Math.abs, round: Math.round
    };
    let i = 0, worked = false, deep = 0;
    const fail = () => { throw new Error('not a sum'); };
    const starts = t => t !== undefined && /^(\d|\.\d|\(|pi$|e$|sqrt|sin|cos|tan|ln|log|abs|round)/.test(t);
    function atom() {
      const t = parts[i++];
      if (++deep > 64) fail();
      let v;
      if (t === '(') {
        v = expr().v;
        if (parts[i] === ')') i++;
        else if (i < parts.length) fail();
      } else if (t === '-') {
        v = -power().v;
      } else if (t === '+') {
        v = power().v;
      } else if (Object.prototype.hasOwnProperty.call(fun, t)) {
        worked = true;
        v = fun[t](atom());
      } else if (t === 'pi' || t === 'e') {
        v = t === 'pi' ? Math.PI : Math.E;
      } else if (t !== undefined && /^(\d|\.\d)/.test(t)) {
        v = Number(t);
      } else {
        fail();
      }
      deep--;
      return v;
    }
    function power() {
      let v = atom();
      if (parts[i] === '^') {
        i++;
        worked = true;
        v = Math.pow(v, power().v);
      }
      if (parts[i] === '%' && !starts(parts[i + 1])) {
        i++;
        worked = true;
        return { v: v / 100, percent: true };
      }
      return { v };
    }
    function term() {
      let a = power();
      for (;;) {
        const t = parts[i];
        if (t === '*' || t === '/' || t === '%' || t === 'of') {
          if (t === 'of' && !a.percent) fail();
          i++;
          worked = true;
          const b = power().v;
          a = { v: t === '/' ? a.v / b : t === '%' ? a.v % b : a.v * b };
        } else {
          return a;
        }
      }
    }
    function expr() {
      let a = term();
      while (parts[i] === '+' || parts[i] === '-') {
        const t = parts[i++];
        worked = true;
        const b = term();
        const by = b.percent ? a.v * b.v : b.v;
        a = { v: t === '+' ? a.v + by : a.v - by };
      }
      return a;
    }
    try {
      const v = expr().v;
      if (i !== parts.length || !worked || !Number.isFinite(v)) return null;
      return String(Number(v.toPrecision(10)));
    } catch (e) {
      return null;
    }
  }

  // One letter wrong, missing, too many, or two swapped.
  function near(a, b) {
    if (Math.abs(a.length - b.length) > 1) return false;
    let i = 0;
    while (i < a.length && a[i] === b[i]) i++;
    const x = a.slice(i), y = b.slice(i);
    return x.slice(1) === y.slice(1) || x.slice(1) === y || x === y.slice(1) || (x[0] === y[1] && x[1] === y[0] && x.slice(2) === y.slice(2));
  }
  function find(q) {
    const rank = it => {
      const name = it.name.toLowerCase(), split = name.split(' ');
      if (name.startsWith(q)) return 0;
      if (split.map(w => w[0]).join('').startsWith(q) && q.length > 1) return 1;
      if (split.some(w => w.startsWith(q))) return 2;
      if (it.words.split(' ').some(w => w.startsWith(q))) return 3;
      // In order, at most three letters skipped at a time, from the start of a word: "dok".
      if (q.length > 2 && new RegExp('(^| )' + Array.from(q, c => c.replace(/[.*+?^${}()|[\]\\]/, '\\$&')).join('.{0,3}')).test(name)) return 3.5;
      if (q.length > 3 && split.concat(it.words.split(' ')).some(w => near(q, w.slice(0, q.length)))) return 4;
      return 9;
    };
    return ITEMS.map(it => [rank(it), it]).filter(r => r[0] < 9).sort((a, b) => a[0] - b[0]).map(r => r[1]);
  }

  const SVG = 'http://www.w3.org/2000/svg';
  function sign(id) {
    const s = document.createElementNS(SVG, 'svg'), u = document.createElementNS(SVG, 'use');
    s.setAttribute('class', 'line');
    s.setAttribute('aria-hidden', 'true');
    u.setAttribute('href', '#' + id);
    s.appendChild(u);
    return s;
  }
  let options = [], chosen = 0;
  function option(el, sig, name, tag) {
    el.setAttribute('role', 'option');
    el.id = 'r' + options.length;
    el.tabIndex = -1;
    el.appendChild(sign(sig));
    const n = document.createElement('span');
    n.textContent = name;
    el.appendChild(n);
    if (tag) {
      const s = document.createElement('small');
      s.textContent = tag;
      el.appendChild(s);
    }
    results.appendChild(el);
    options.push(el);
    return el;
  }
  function link(it, tag) {
    const a = document.createElement('a');
    a.href = it.href;
    option(a, it.sign, it.name, tag);
    a.addEventListener('click', () => {
      // A place on this page: the focus goes there, and not back to the button.
      if (it.href.startsWith('#')) {
        opener = null;
        const to = document.querySelector(it.href);
        show(null);
        to.tabIndex = -1;
        to.focus({ preventScroll: true });
      }
    });
  }
  function choose(n) {
    if (!options.length) {
      query.removeAttribute('aria-activedescendant');
      return;
    }
    chosen = (n + options.length) % options.length;
    options.forEach((o, i) => o.setAttribute('aria-selected', String(i === chosen)));
    query.setAttribute('aria-activedescendant', options[chosen].id);
    if (open === 'start') options[chosen].scrollIntoView({ block: 'nearest' });
  }
  function search() {
    const q = query.value.trim().toLowerCase();
    results.textContent = '';
    options = [];
    results.classList.toggle('grid', !q);
    if (!q) {
      ITEMS.forEach(it => link(it));
    } else {
      const value = sum(q);
      if (value !== null) {
        const b = document.createElement('button');
        b.type = 'button';
        option(b, 'i-sum', value, 'Copy');
        b.addEventListener('click', () => copy(value, b.querySelector('small')));
      }
      find(q).slice(0, 6).forEach(it => link(it, it.href.startsWith('#') ? 'On this page' : 'GitHub'));
    }
    if (!options.length) {
      const p = document.createElement('p');
      p.className = 'none';
      p.textContent = 'Nothing on this page by that name.';
      results.appendChild(p);
    }
    said.textContent = !q ? '' : options.length === 1 ? '1 result' : options.length + ' results';
    choose(0);
  }
  query.addEventListener('input', () => {
    search();
    settle();
  });
  query.addEventListener('keydown', e => {
    const grid = results.classList.contains('grid');
    const cols = grid ? getComputedStyle(results).gridTemplateColumns.split(' ').length : 1;
    let by = 0;
    // A list stands on the field, so up leads on; the grid reads from the top.
    if (e.key === 'ArrowUp') by = grid ? -cols : 1;
    else if (e.key === 'ArrowDown') by = grid ? cols : -1;
    else if (grid && e.key === 'ArrowLeft') by = -1;
    else if (grid && e.key === 'ArrowRight') by = 1;
    else if (e.key === 'Enter' && options[chosen]) {
      e.preventDefault();
      options[chosen].click();
      return;
    } else {
      return;
    }
    e.preventDefault();
    choose(chosen + by);
  });
  function openSearch(from) {
    if (open === 'start') {
      query.focus({ preventScroll: true });
      return;
    }
    query.value = '';
    show('start', 'click');
    opener = from;
    search();
    settle();
    query.focus({ preventScroll: true });
  }
  for (const b of [mark, dockSearch]) {
    b.addEventListener('click', () => {
      if (open === 'start') close(true);
      else openSearch(b);
    });
  }

  // ---- The dock -------------------------------------------------------------------------------------------------

  let goingDown = false, lastY = window.scrollY;
  const hero = $('top'), slab = $('slab');
  function tuck() {
    // Out of the way while reading on, and while the first screen is longer than the window.
    const covered = hero.offsetHeight > H + 8 && window.scrollY < hero.offsetHeight - H;
    const want = (goingDown || covered) && open !== 'start' && !dock.contains(document.activeElement) && document.activeElement !== nub;
    if (want !== tucked) {
      tucked = want;
      if (want) {
        hovered = -1;
        grow.forEach(g => g.go(1));
      }
      settle();
    }
  }
  window.addEventListener('scroll', () => {
    const y = window.scrollY;
    const end = y + window.innerHeight > root.scrollHeight - 90;
    if (Math.abs(y - lastY) > 6) {
      goingDown = y > lastY && y > 80 && !end;
      lastY = y;
      tuck();
    } else if (y < 8 || end) {
      goingDown = false;
      tuck();
    }
  }, { passive: true });
  function untuck() {
    goingDown = false;
    tucked = false;
    settle();
  }
  nub.addEventListener('click', untuck);
  nub.addEventListener('pointerenter', e => { if (e.pointerType === 'mouse') untuck(); });

  function label(i) {
    hovered = i;
    if (i < 0) {
      S.bh.go(0);
      return wake();
    }
    bud.textContent = icons[i].dataset.label;
    const wide = bud.offsetWidth + 30;
    const extra = grow.map(g => (g.goal - 1) * icon);
    const total = extra.reduce((a, b) => a + b, 0);
    const x = W / 2 + (i - (icons.length - 1) / 2) * (icon + GAP) + extra.slice(0, i).reduce((a, b) => a + b, 0) + extra[i] / 2 - total / 2;
    // From nothing it rises where it is wanted; once out it goes on with the pointer.
    if (S.bh.x < 1) {
      S.bx.set(x);
      S.bwid.set(wide);
    } else {
      S.bx.go(x);
      S.bwid.go(wide);
    }
    // Clear of an icon that has grown.
    S.bh.go(36);
    wake();
  }
  function swell(x) {
    icons.forEach((el, i) => {
      const c = W / 2 + (i - (icons.length - 1) / 2) * (icon + GAP);
      const near_ = x === null || reduce.matches ? 0 : Math.max(0, 1 - Math.abs(x - c) / (icon * 2));
      grow[i].go(1 + 0.3 * near_ * near_);
    });
    S.dw.go(tucked ? 130 : dockWide());
    if (open !== 'start') S.sw.go(dockWide());
  }
  let onDock = false;
  document.addEventListener('pointermove', e => {
    if (e.pointerType !== 'mouse' || !W) return;
    const here = !tucked && open !== 'start' && e.clientY > H - side - dockH - (onDock ? 26 : 0) && Math.abs(e.clientX - W / 2) < dockWide() / 2 + 6;
    if (!here && !onDock) return;
    onDock = here;
    swell(here ? e.clientX : null);
    let i = -1;
    if (here) {
      const n = Math.round((e.clientX - W / 2) / (icon + GAP) + (icons.length - 1) / 2);
      i = clamp(n, 0, icons.length - 1);
    }
    label(i);
  }, { passive: true });
  root.addEventListener('pointerleave', () => {
    if (!onDock) return;
    onDock = false;
    swell(null);
    label(-1);
  });
  icons.forEach((el, i) => {
    el.addEventListener('focus', () => { if (el.matches(':focus-visible')) label(i); });
    el.addEventListener('blur', () => label(-1));
  });

  // ---- The bar: time, sections ------------------------------------------------------------------------------------

  const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
  const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
  let minute = 0;
  function clock() {
    clearTimeout(minute);
    const d = new Date();
    $('time').textContent = d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
    $('date').textContent = `${DAYS[d.getDay()]} ${d.getDate()} ${MONTHS[d.getMonth()].slice(0, 3)}`;
    if (!document.hidden) minute = setTimeout(clock, 60050 - d.getSeconds() * 1000 - d.getMilliseconds());
  }

  const title = $('title');
  const GROUP = { top: 'top', shape: 'shape', search: 'shape', panel: 'shape', busy: 'shape', docked: 'shape', desktops: 'shape', yours: 'shape', keys: 'shape', light: 'light', safe: 'safe', questions: 'questions', next: 'next' };
  function section(el) {
    const group = GROUP[el.id];
    all('.dots a, .dock a[data-sec]').forEach(a => {
      if (a.dataset.sec === group) a.setAttribute('aria-current', 'true');
      else a.removeAttribute('aria-current');
    });
    if (title.textContent !== el.dataset.title) {
      title.textContent = el.dataset.title;
      if (!reduce.matches) title.animate([{ opacity: 0, transform: 'translateY(7px)' }, { opacity: 1, transform: 'none' }], { duration: 220, easing: 'ease-out' });
    }
  }
  const watch = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) section(e.target); }), { rootMargin: '-45% 0px -54% 0px' });
  all('main > section').forEach(s => watch.observe(s));
  // The last section is too short to ever reach the middle of the window.
  window.addEventListener('scroll', () => {
    if (window.scrollY + window.innerHeight > root.scrollHeight - 8) section($('next'));
  }, { passive: true });

  // ---- The home panel: a month and music that is not there ---------------------------------------------------------

  let viewed = new Date(new Date().getFullYear(), new Date().getMonth(), 1);
  function month() {
    const today = new Date();
    const y = viewed.getFullYear(), m = viewed.getMonth();
    $('monthname').textContent = MONTHS[m] + (y === today.getFullYear() ? '' : ' ' + y);
    const rows = $('calendar').tBodies[0];
    rows.textContent = '';
    const day = new Date(y, m, 1 - new Date(y, m, 1).getDay());
    for (let w = 0; w < 6; w++) {
      const tr = rows.insertRow();
      for (let d = 0; d < 7; d++) {
        const td = tr.insertCell();
        const s = document.createElement('span');
        s.textContent = day.getDate();
        td.appendChild(s);
        if (day.getMonth() !== m) td.className = 'other';
        if (day.toDateString() === today.toDateString()) {
          td.className = 'today';
          td.setAttribute('aria-current', 'date');
        }
        day.setDate(day.getDate() + 1);
      }
    }
  }
  $('before').addEventListener('click', () => { viewed.setMonth(viewed.getMonth() - 1); month(); });
  $('after').addEventListener('click', () => { viewed.setMonth(viewed.getMonth() + 1); month(); });

  const spectrum = $('spectrum'), wave = $('wave'), play = $('play');
  const bars = Array.from({ length: 28 }, () => spectrum.appendChild(document.createElement('i')));
  const levels = bars.map(() => new Spring(0.1, 28, 0.004));
  let playing = false, position = 85, shownSecond = -1, beat = 0;

  function loud(k) {
    return 0.1 + Math.random() * (1 - k / 40) * (k % 7 === 6 ? 0.3 : 0.9);
  }
  function drawBars() {
    levels.forEach((l, k) => style(bars[k], 'transform', `scaleY(${l.x.toFixed(3)})`));
  }
  function drawSong() {
    const s = Math.floor(position);
    if (s === shownSecond) return;
    shownSecond = s;
    $('at').textContent = `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
    const x = 220 * position / 214;
    let d = 'M1.5 7';
    for (let i = 3; i < x - 4; i += 2) d += `L${i} ${(7 + 3.2 * Math.sin(i / 3.6)).toFixed(2)}`;
    wave.querySelector('.done').setAttribute('d', d);
    wave.querySelector('.rest').setAttribute('d', `M${Math.min(x + 6, 218).toFixed(1)} 7H218`);
    wave.querySelector('.knob').setAttribute('x', (x - 2).toFixed(1));
  }
  function singingNow() {
    return open === 'home' && !reduce.matches && !document.hidden && (playing || levels.some(l => l.moving()));
  }
  function music(dt) {
    if (!singingNow()) return false;
    if (playing) {
      position = (position + dt) % 214;
      beat -= dt;
      if (beat <= 0) {
        beat = 0.13;
        levels.forEach((l, k) => l.go(loud(k)));
      }
      drawSong();
    }
    levels.forEach(l => l.step(dt));
    drawBars();
    return true;
  }
  function shownPlaying() {
    play.setAttribute('aria-pressed', String(playing));
    play.setAttribute('aria-label', playing ? 'Pause the made-up music' : 'Play the made-up music');
    if (!playing) levels.forEach(l => l.go(0.1));
  }
  play.addEventListener('click', () => {
    playing = !playing;
    shownPlaying();
    wake();
  });
  function skip(to) {
    position = to;
    shownSecond = -1;
    drawSong();
  }
  $('prev').addEventListener('click', () => skip(0));
  $('forth').addEventListener('click', () => skip((position + 20) % 214));

  // ---- Quick settings: wallpaper, dark or light, solid or glass ------------------------------------------------------

  let kept = {};
  try { kept = JSON.parse(localStorage.getItem('suave-page')) || {}; } catch (e) { kept = {}; }
  const chosenNow = () => ({
    wall: root.dataset.wall,
    mode: ['dark', 'light'].includes(kept.mode) ? kept.mode : 'system',
    material: root.dataset.material
  });
  const wall = $('wall');
  const theme = document.querySelector('meta[name="theme-color"]');
  let themed = 0;
  function themeColour() {
    clearTimeout(themed);
    themed = setTimeout(() => theme.setAttribute('content', getComputedStyle(root).getPropertyValue('--body').trim()), 500);
  }
  function paper() {
    const n = root.dataset.wall;
    if (wall.getAttribute('src') === `img/wall-${n}.webp`) return;
    wall.srcset = `img/wall-${n}-s.webp 960w, img/wall-${n}.webp 1920w`;
    wall.src = `img/wall-${n}.webp`;
  }
  function checked() {
    const now = chosenNow();
    all('[data-set]').forEach(b => {
      const on = now[b.dataset.set] === b.dataset.value;
      b.setAttribute('aria-checked', String(on));
      b.tabIndex = on ? 0 : -1;
    });
  }
  function apply(set, value) {
    kept[set] = value;
    try { localStorage.setItem('suave-page', JSON.stringify(kept)); } catch (e) { /* not kept, that is all */ }
    if (set === 'mode') root.dataset.mode = value === 'system' ? (light.matches ? 'light' : 'dark') : value;
    else root.dataset[set] = value;
    if (set === 'wall') paper();
    if (set === 'material' && value !== 'glass') frost.style.clipPath = '';
    checked();
    themeColour();
    render();
  }
  all('[data-set]').forEach(b => b.addEventListener('click', () => apply(b.dataset.set, b.dataset.value)));
  // One stop for Tab in each group, the arrows go through it.
  all('[role="radiogroup"]').forEach(group => {
    group.addEventListener('keydown', e => {
      const step = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
      if (!step) return;
      e.preventDefault();
      const set = all('[role="radio"]', group);
      const next = set[(set.indexOf(document.activeElement) + step + set.length) % set.length];
      next.focus();
      next.click();
    });
  });
  light.addEventListener('change', () => {
    if (chosenNow().mode !== 'system') return;
    root.dataset.mode = light.matches ? 'light' : 'dark';
    themeColour();
  });

  // ---- On the page -------------------------------------------------------------------------------------------------

  // The first screen is drawn like the screen of Suave: the wallpaper in an opening, and the words in a swelling of its edge.
  const slabshape = $('slabshape'), slabBody = slabshape.querySelector('.body'), slabShades = all('.shade', slabshape);
  function shapeHero() {
    // The edge of the words ends clear of the dock, or takes all of it in: one that ran into the dock would leave a
    // sharp corner where the two meet.
    style(slab, 'width', '');
    slab.classList.remove('tight');
    const half = (icons.length * (icon + GAP) - GAP + 32) / 2, ROOM = 48;
    let reach = slab.offsetLeft + slab.offsetWidth;
    if (W > 600 && reach > W / 2 - half - ROOM && reach < W / 2 + half + ROOM) {
      const narrow = Math.floor(W / 2 - half - ROOM - slab.offsetLeft);
      if (narrow >= 400) {
        slab.classList.add('tight');
        style(slab, 'width', `${narrow}px`);
        reach = slab.offsetLeft + narrow;
      } else {
        reach = Math.ceil(W / 2 + half + ROOM);
      }
    }
    // Room for the dock where it would lie on the words.
    const under = slab.offsetLeft + slab.offsetWidth > W / 2 - half - 24;
    style(slab, 'paddingBottom', under ? `${dockH + 16}px` : '');
    const w = hero.clientWidth, h = hero.clientHeight, top = slab.offsetTop, edge = reach;
    // A hair under the frame, so that no seam shows where the two meet.
    const l = side - 1.5, r = w - side + 1.5;
    const wide = edge > w - side - 110;
    const corners = wide
      ? [at(l, -80, 0), at(r, -80, 0), at(r, top, 30), at(l, top, 30)]
      // In a low window the words reach the bar, and no sliver of wallpaper is left above them.
      : top < BAR + 56 ? [at(edge, BAR, 26), at(r, BAR, 0), at(r, h, 26), at(edge, h, 30)]
        : [at(l, -80, 0), at(r, -80, 0), at(r, h, 26), at(edge, h, 30), at(edge, top, 34), at(l, top, 26)];
    // Where the words take the whole width, the picture only needs to fill what is left above them.
    style(wall, 'height', wide ? `${top + 40}px` : '');
    const inner = soften(corners);
    attr(slabBody, 'd', `M${l} -60H${r}V${h + 2}H${l}Z${inner}`);
    // The glass has the same outline.
    style($('slabfrost'), 'clipPath', `path(evenodd, "M${l} -60H${r}V${h + 2}H${l}Z${inner}")`);
    slabShades.forEach(s => attr(s, 'd', inner));
  }

  const film = document.querySelector('#frames img');
  const filmAt = $('film-at');
  function filmTo(k) {
    S.film.go(k);
    filmAt.value = String(k);
    wake();
  }
  $('film-play').addEventListener('click', () => filmTo(S.film.goal > 5 ? 0 : 11));
  filmAt.addEventListener('input', () => {
    S.film.set(Number(filmAt.value));
    render();
  });
  // It opens once by itself when it comes into view. It is closed before that, out of sight, so that nothing jumps.
  const once = new IntersectionObserver(es => {
    if (!es.some(e => e.isIntersecting)) return;
    once.disconnect();
    if (S.film.goal === 0) setTimeout(() => filmTo(11), 250);
  }, { threshold: 0.7 });

  const look = $('look');
  all('[data-look]').forEach(b => {
    b.tabIndex = b.getAttribute('aria-checked') === 'true' ? 0 : -1;
    b.addEventListener('click', () => {
      all('[data-look]').forEach(o => {
        o.setAttribute('aria-checked', String(o === b));
        o.tabIndex = o === b ? 0 : -1;
      });
      look.src = `img/look-${b.dataset.look}.webp`;
      look.alt = `Suave in the shape called ${b.textContent}`;
    });
  });

  const toast = $('toast');
  function copy(text, say, pick) {
    const done = () => {
      const was = say.dataset.was || (say.dataset.was = say.textContent);
      say.textContent = 'Copied';
      toast.textContent = 'Copied';
      setTimeout(() => {
        say.textContent = was;
        toast.textContent = '';
      }, 1600);
    };
    // Where the clipboard is not to be had, the line is marked for Ctrl+C.
    const mark_ = () => {
      if (!pick) return;
      const r = document.createRange();
      r.selectNodeContents(pick);
      const s = getSelection();
      s.removeAllRanges();
      s.addRange(r);
    };
    if (navigator.clipboard) navigator.clipboard.writeText(text).then(done, mark_);
    else mark_();
  }
  all('button[data-copy]').forEach(b => b.addEventListener('click', () => {
    const code = $(b.dataset.copy);
    copy(code.textContent.trim(), b.querySelector('span'), code);
  }));
  // Questions open one at a time where the browser does that by itself; the undo note grows the first screen.
  document.querySelector('.undo').addEventListener('toggle', shapeHero);

  // ---- Start ---------------------------------------------------------------------------------------------------------

  function fit() {
    measure();
    shapeHero();
    settle();
    // A new size is not a movement.
    springs.forEach(s => { if (s !== S.in && s !== S.film) s.set(s.goal); });
    render();
  }
  let sizes = '';
  new ResizeObserver(() => {
    const now = [frame.clientWidth, frame.clientHeight, hero.clientWidth, hero.clientHeight, slab.offsetWidth, slab.offsetHeight].join();
    if (now === sizes) return;
    sizes = now;
    requestAnimationFrame(() => {
      fit();
      tuck();
    });
  }).observe(document.body);
  window.addEventListener('resize', () => {
    fit();
    tuck();
  });
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      cancelAnimationFrame(raf);
      raf = 0;
      last = 0;
      clearTimeout(minute);
    } else {
      clock();
      wake();
    }
  });
  reduce.addEventListener('change', wake);

  clock();
  month();
  drawSong();
  levels.forEach((l, k) => l.set(loud(k)));
  drawBars();
  checked();
  paper();
  themeColour();
  measure();
  S.pw.set(pill.offsetWidth + 24);
  S.dw.set(dockWide());
  S.sw.set(dockWide());
  if (!reduce.matches && $('frames').getBoundingClientRect().top > H) {
    S.film.set(0);
    filmAt.value = '0';
    once.observe($('frames'));
  }
  shapeHero();
  search();

  // The bar flows in, and then the dock swells out of the lower edge.
  S.in.go(1);
  settle();
  render();
  const enter = () => {
    entered = true;
    tuck();
    settle();
  };
  if (reduce.matches) enter();
  else setTimeout(enter, 180);
  requestAnimationFrame(() => root.classList.add('ready'));
  window.suaveUp = true;
})();
