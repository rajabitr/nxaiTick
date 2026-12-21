// Theme switch, title search and the mobile menu. No dependencies.
(function () {
  var root = document.body.dataset.root || '';
  var html = document.documentElement;
  document.getElementById('theme').addEventListener('click', function () {
    var next = html.dataset.theme === 'light' ? 'dark' : 'light';
    html.dataset.theme = next;
    try { localStorage.setItem('nxt-docs-theme', next); } catch (e) {}
  });
  var menu = document.getElementById('menu');
  menu.addEventListener('click', function () {
    var open = document.body.classList.toggle('menu-open');
    menu.setAttribute('aria-expanded', String(open));
  });
  var current = document.querySelector('#sidebar a.current');
  if (current && current.scrollIntoView) current.scrollIntoView({ block: 'center' });

  var input = document.getElementById('q');
  var list = document.getElementById('results');
  var entries = null;
  var active = -1;
  function load(cb) {
    if (entries) return cb();
    fetch(root + 'search-index.json').then(function (r) { return r.json(); }).then(function (j) { entries = j; cb(); }).catch(function () { entries = []; cb(); });
  }
  function score(e, words) {
    var t = e.t.toLowerCase(), h = (e.h || '').toLowerCase(), d = (e.d || '').toLowerCase(), u = e.u.toLowerCase(), total = 0;
    for (var i = 0; i < words.length; i++) {
      var w = words[i], s = 0;
      if (t === w) s = 100; else if (t.indexOf(w) === 0) s = 60; else if (t.indexOf(w) >= 0) s = 40;
      else if (u.indexOf(w) >= 0) s = 20; else if (h.indexOf(w) >= 0) s = 10; else if (d.indexOf(w) >= 0) s = 4;
      if (!s) return 0;
      total += s;
    }
    return total;
  }
  function render(items) {
    list.textContent = '';
    active = -1;
    if (!items.length) {
      var n = document.createElement('li'); n.className = 'none'; n.textContent = 'Nothing found'; list.appendChild(n); list.hidden = false; return;
    }
    items.forEach(function (e) {
      var li = document.createElement('li'), a = document.createElement('a'), sm = document.createElement('small');
      a.href = root + e.u; a.textContent = e.t; sm.textContent = e.s; a.appendChild(sm); li.appendChild(a); list.appendChild(li);
    });
    list.hidden = false;
  }
  function search() {
    var q = input.value.trim().toLowerCase();
    if (!q) { list.hidden = true; return; }
    load(function () {
      var words = q.split(/\s+/);
      var hits = entries.map(function (e) { return { e: e, s: score(e, words) }; }).filter(function (x) { return x.s > 0; })
        .sort(function (a, b) { return b.s - a.s || a.e.t.length - b.e.t.length; }).slice(0, 12).map(function (x) { return x.e; });
      render(hits);
    });
  }
  function move(d) {
    var items = list.querySelectorAll('li:not(.none)');
    if (!items.length) return;
    if (active >= 0) items[active].classList.remove('on');
    active = (active + d + items.length) % items.length;
    items[active].classList.add('on');
    items[active].scrollIntoView({ block: 'nearest' });
  }
  input.addEventListener('input', search);
  input.addEventListener('focus', search);
  input.addEventListener('keydown', function (ev) {
    if (ev.key === 'ArrowDown') { ev.preventDefault(); move(1); }
    else if (ev.key === 'ArrowUp') { ev.preventDefault(); move(-1); }
    else if (ev.key === 'Enter') { var a = list.querySelector('li.on a') || list.querySelector('li a'); if (a) location.href = a.href; }
    else if (ev.key === 'Escape') { list.hidden = true; input.blur(); }
  });
  document.addEventListener('click', function (ev) { if (!ev.target.closest('.search')) list.hidden = true; });
  document.addEventListener('keydown', function (ev) {
    if (ev.key === '/' && document.activeElement !== input && !/INPUT|TEXTAREA|SELECT/.test(document.activeElement.tagName)) { ev.preventDefault(); input.focus(); }
  });
})();
