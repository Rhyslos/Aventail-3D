(function () {
  "use strict";
  var doc = document;
  var root = doc.documentElement;
  var main = doc.getElementById("main");
  var toc = doc.getElementById("toc");
  var input = doc.getElementById("guide-search");
  var results = doc.getElementById("results");
  var progress = doc.getElementById("progress");
  var tocRead = doc.getElementById("toc-read");
  var crumbChapter = doc.getElementById("crumb-chapter");
  var crumbSection = doc.getElementById("crumb-section");
  var crumbSep = doc.querySelector("#crumb .sep");
  var toTop = doc.getElementById("to-top");
  var toast = doc.getElementById("toast");
  var heard = doc.getElementById("heard");
  var each = function (list, f) { Array.prototype.forEach.call(list, f); };
  var store = {
    get: function (k) { try { return window.localStorage.getItem(k); } catch (e) { return null; } },
    set: function (k, v) { try { window.localStorage.setItem(k, v); } catch (e) { /* file:// or a private window */ } }
  };
  function here() { return location.pathname + location.search; }
  function setHash(id) {
    try { history.replaceState(null, "", id ? "#" + id : here()); } catch (e) { /* some file:// setups refuse */ }
  }
  var toastTimer = null;
  function say(text) {
    toast.textContent = text;
    toast.classList.add("shown");
    window.clearTimeout(toastTimer);
    toastTimer = window.setTimeout(function () { toast.classList.remove("shown"); }, 1600);
  }

  /* Words for a screen reader alone. The same words twice in a row are
     told again, so the line is emptied first. */
  var heardTimer = null;
  function tell(text, wait) {
    window.clearTimeout(heardTimer);
    heard.textContent = "";
    if (text) { heardTimer = window.setTimeout(function () { heard.textContent = text; }, wait || 60); }
  }
  /* Somebody who asked the system for less movement gets none. */
  function calm() { return !!(window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches); }

  /* Theme: as the system (Auto), light or dark. The <head> script has
     already set the stored one, so this only keeps the button right. */
  var themeButton = doc.getElementById("theme-button");
  var modes = ["system", "light", "dark"];
  var names = { system: "Auto", light: "Light", dark: "Dark" };
  var says = { system: "follows the system", light: "light", dark: "dark" };
  function applyTheme(t) {
    if (t === "light" || t === "dark") { root.setAttribute("data-theme", t); } else { root.removeAttribute("data-theme"); t = "system"; }
    themeButton.dataset.mode = t;
    themeButton.querySelector(".label").textContent = names[t];
    var next = modes[(modes.indexOf(t) + 1) % modes.length];
    themeButton.title = "Theme: " + names[t] + " (" + says[t] + "). Click for " + names[next] + ".";
    themeButton.setAttribute("aria-label", themeButton.title);
    return t;
  }
  var theme = applyTheme(store.get("guide-theme") || "system");
  themeButton.addEventListener("click", function () {
    theme = applyTheme(modes[(modes.indexOf(theme) + 1) % modes.length]);
    store.set("guide-theme", theme);
    tell("Theme: " + names[theme]);
  });

  function headingOf(el) {
    if (/^H[1-6]$/.test(el.tagName)) { return el; }
    return el.querySelector("h1, h2, h3, h4, h5, h6");
  }
  function titleOf(h) { return h.textContent.replace(/\s+/g, " ").trim(); }

  /* Contents: the chapters, numbered, each with its sections. Only the
     chapter being read is opened out, so the list stays short. */
  var chapters = Array.prototype.slice.call(main.querySelectorAll("section.chapter"));
  var places = [];   /* chapters and sections in page order: {id, el, chapter, link, title} */
  var list = doc.createElement("ol");
  chapters.forEach(function (chapter, i) {
    var head = headingOf(chapter);
    var title = chapter.id === "welcome" ? "Welcome" : titleOf(head);
    chapter.guideTitle = title;
    chapter.guideNum = i;
    if (i > 0) { head.setAttribute("data-num", String(i)); }
    var li = doc.createElement("li");
    var a = doc.createElement("a");
    a.href = "#" + chapter.id;
    a.innerHTML = '<span class="num">' + (i > 0 ? i : "") + "</span>";
    a.appendChild(doc.createTextNode(" " + title));
    li.appendChild(a);
    chapter.tocItem = li;
    places.push({ id: chapter.id, el: chapter, chapter: chapter, link: a, title: title, sub: false });
    var subs = chapter.querySelectorAll(":scope > section[id]");
    if (subs.length) {
      var inner = doc.createElement("ol");
      each(subs, function (sub) {
        var h = headingOf(sub);
        if (!h) { return; }
        var li2 = doc.createElement("li");
        var a2 = doc.createElement("a");
        a2.href = "#" + sub.id;
        var t = titleOf(h);
        a2.textContent = t;
        li2.appendChild(a2);
        inner.appendChild(li2);
        places.push({ id: sub.id, el: sub, chapter: chapter, link: a2, title: t, sub: true });
      });
      li.appendChild(inner);
    }
    list.appendChild(li);
  });
  toc.appendChild(list);
  var placeById = {};
  places.forEach(function (p) { placeById[p.id] = p; });

  /* At the end of each chapter: the one before and the one after. */
  function card(pager, dir, id, where, name) {
    var a = doc.createElement("a");
    a.className = dir;
    a.href = "#" + id;
    a.innerHTML = '<span class="dir"></span> <span class="name"></span>';
    a.firstChild.textContent = (dir === "prev" ? "← Previous" : "Next →") + where;
    a.lastChild.textContent = name;
    pager.appendChild(a);
  }
  chapters.forEach(function (chapter, i) {
    var pager = doc.createElement("nav");
    pager.className = "pager";
    pager.setAttribute("aria-label", "Before and after " + chapter.guideTitle);
    function to(other, dir) { card(pager, dir, other.id, other.guideNum > 0 ? " · Chapter " + other.guideNum : "", other.guideTitle); }
    if (i > 0) { to(chapters[i - 1], "prev"); }
    if (i < chapters.length - 1) { to(chapters[i + 1], "next"); }
    chapter.appendChild(pager);
  });

  /* Where you are: lit in the contents, named in the top bar, kept in the
     address (replaced, never added, so Back still leaves the page). */
  /* How much of the window it covers: nothing once it has scrolled away,
     as it does on a very low window. */
  function topBar() { return Math.max(0, doc.querySelector(".top").getBoundingClientRect().bottom); }
  var current = null;
  var only = null;      /* the one place shown, with one page at a time */
  var hashTimer = null;
  var userScrolled = false;
  function readingLine() { return topBar() + 64; }
  function findCurrent() {
    if (only) { return only; }
    var line = readingLine();
    var best = places[0];
    for (var i = 0; i < places.length; i++) {
      if (places[i].el.getBoundingClientRect().top <= line) { best = places[i]; } else { break; }
    }
    /* At the very bottom the last short sections never reach the line. */
    if (window.innerHeight + window.scrollY >= doc.documentElement.scrollHeight - 4) {
      for (var j = places.length - 1; j >= 0; j--) {
        if (places[j].el.getBoundingClientRect().top < window.innerHeight * 0.6) { best = places[j]; break; }
      }
    }
    return best;
  }
  function keepInView(a) {
    /* Closed behind its button on a narrow screen: nothing to keep. */
    if (window.getComputedStyle(toc).visibility === "hidden") { return; }
    var tr = toc.getBoundingClientRect(), ar = a.getBoundingClientRect();
    if (ar.top < tr.top + 60 || ar.bottom > tr.bottom - 60) {
      toc.scrollTop += ar.top - tr.top - tr.height / 3;
    }
  }
  function show(place) {
    if (place === current) { return; }
    var oldChapter = current && current.chapter;
    if (current) { current.link.classList.remove("current"); current.link.removeAttribute("aria-current"); }
    if (oldChapter && oldChapter !== place.chapter) { oldChapter.tocItem.classList.remove("open", "active"); }
    current = place;
    var ch = place.chapter;
    ch.tocItem.classList.add("open", "active");
    if (place.sub) { place.link.classList.add("current"); }
    place.link.setAttribute("aria-current", "location");
    printButton.textContent = place.sub || place === places[0] ? "Print page" : "Print chapter";
    crumbChapter.textContent = "";
    if (ch.guideNum > 0) {
      var n = doc.createElement("span");
      n.className = "num";
      n.textContent = ch.guideNum + ". ";
      crumbChapter.appendChild(n);
    }
    crumbChapter.appendChild(doc.createTextNode(ch.guideTitle));
    crumbChapter.href = "#" + ch.id;
    crumbSection.textContent = place.sub ? place.title : "";
    crumbSep.classList.toggle("hidden", !place.sub);
    keepInView(place.sub ? place.link : ch.tocItem.firstChild);
    if (userScrolled) {
      window.clearTimeout(hashTimer);
      hashTimer = window.setTimeout(function () {
        setHash(window.scrollY < 40 ? "" : current.id);
      }, 200);
    }
  }
  function onScroll() {
    var max = doc.documentElement.scrollHeight - window.innerHeight;
    var f = max > 0 ? Math.min(1, Math.max(0, window.scrollY / max)) : 0;
    progress.style.transform = "scaleX(" + f.toFixed(4) + ")";
    tocRead.textContent = Math.round(f * 100) + "% read";
    toTop.classList.toggle("shown", window.scrollY > 900);
    show(findCurrent());
  }
  var ticking = false;
  window.addEventListener("scroll", function () {
    if (!ticking) { ticking = true; window.requestAnimationFrame(function () { ticking = false; onScroll(); }); }
  }, { passive: true });
  ["wheel", "touchmove", "keydown"].forEach(function (t) {
    window.addEventListener(t, function () { userScrolled = true; }, { passive: true });
  });
  window.addEventListener("resize", onScroll);
  window.addEventListener("load", onScroll);

  /* One page of the manual at a time, for whoever finds all of it at once
     too much, and for screen readers, which else read in the whole manual
     first. Off as standard. What is put away can still be found with the
     browser's own search, where the browser can do that. */
  var single = false;
  var singlePager = doc.createElement("nav");
  singlePager.className = "pager single-pager";
  singlePager.setAttribute("aria-label", "Pages before and after");
  chapters[chapters.length - 1].insertAdjacentElement("afterend", singlePager);
  function placeOf(el) {
    var s = el.closest("section.topic") || el.closest("section.chapter");
    return s ? placeById[s.id] : null;
  }
  /* Shows one place alone: a page, or a chapter's opening (with `whole`,
     all its pages too, for printing). Without a place, everything. */
  function showOnly(place, whole) {
    only = place;
    root.classList.toggle("single", !!place);
    chapters.forEach(function (c) {
      var mine = !place || c === place.chapter;
      c.classList.toggle("away", !mine);
      c.classList.toggle("page-only", mine && !!place && place.sub);
      each(c.querySelectorAll(":scope > section"), function (s) {
        if (!place || (mine && (whole || s === place.el))) { s.removeAttribute("hidden"); }
        else { s.setAttribute("hidden", "until-found"); }
      });
    });
    singlePager.textContent = "";
    if (!place) { return; }
    var at = places.indexOf(place);
    if (at > 0) { card(singlePager, "prev", places[at - 1].id, "", places[at - 1].title); }
    if (at < places.length - 1) { card(singlePager, "next", places[at + 1].id, "", places[at + 1].title); }
  }
  /* Before going to an element: its page is the one shown. */
  function reveal(el) {
    var place = single && placeOf(el);
    if (place && place !== only) { showOnly(place); checkScrollers(); }
  }
  main.addEventListener("beforematch", function (e) { if (single) { reveal(e.target); onScroll(); } });
  function toolButton(id, text, f) {
    var b = doc.createElement("button");
    b.type = "button";
    b.id = id;
    b.textContent = text;
    b.addEventListener("click", f);
    return b;
  }
  var singleButton = toolButton("one-page", "One page at a time", function () {
    setSingle(!single);
    store.set("guide-single", single ? "yes" : "no");
    if (current.el !== places[0].el) { current.el.scrollIntoView({ block: "start" }); } else { window.scrollTo(0, 0); }
    onScroll();
    tell(single ? "Showing " + current.title + " alone" : "Showing the whole manual");
  });
  function setSingle(on) {
    single = on;
    singleButton.setAttribute("aria-pressed", on ? "true" : "false");
    showOnly(on ? current || places[0] : null);
    checkScrollers();
  }
  /* Printing: only the page (or the chapter) being read. Its pictures are
     loaded first; what was shown comes back afterwards. */
  var printButton = toolButton("print-page", "Print page", function () {
    var place = current, y = window.scrollY, was = only;
    showOnly(place, !place.sub);
    var waits = Array.prototype.map.call(place.el.querySelectorAll("img"), function (img) {
      img.loading = "eager";
      return img.decode ? img.decode().catch(function () { /* printed without it */ }) : null;
    });
    var enough = new Promise(function (go) { window.setTimeout(go, 5000); });
    Promise.race([Promise.all(waits), enough]).then(function () {
      window.addEventListener("afterprint", function back() {
        window.removeEventListener("afterprint", back);
        showOnly(was);
        window.scrollTo(0, y);
        onScroll();
      });
      window.print();
    });
  });
  var tools = doc.createElement("div");
  tools.className = "toc-tools";
  tools.appendChild(singleButton);
  tools.appendChild(printButton);
  toc.insertBefore(tools, list);

  /* Wide tables and code scroll sideways on their own. Where one does, it
     is a stop for Tab, so the arrow keys can move it. */
  var scrollers = main.querySelectorAll(".table-wrap, pre");
  function checkScrollers() {
    var over = Array.prototype.map.call(scrollers, function (s) { return s.scrollWidth > s.clientWidth + 1; });
    each(scrollers, function (s, i) {
      if (over[i] === (s.tabIndex === 0)) { return; }
      if (over[i]) {
        var t = s.querySelector("table");
        s.tabIndex = 0;
        s.setAttribute("role", "group");
        s.setAttribute("aria-label", (t ? "Table " + (t.getAttribute("aria-label") || "") : "Code") + ", scrolls sideways");
      } else { ["tabindex", "role", "aria-label"].forEach(function (k) { s.removeAttribute(k); }); }
    });
  }
  var scrollersTimer = null;
  window.addEventListener("resize", function () {
    window.clearTimeout(scrollersTimer);
    scrollersTimer = window.setTimeout(checkScrollers, 150);
  });
  onScroll();
  setSingle(store.get("guide-single") === "yes");

  /* Landing somewhere lights its heading for a moment, so the eye finds it. */
  var BLOCK = "h1, h2, h3, h4, h5, h6, p, li, td, th, dt, dd, figcaption, pre";
  function lit(el, name, time) {
    each(main.querySelectorAll("." + name), function (o) { o.classList.remove(name); });
    void el.offsetWidth;
    el.classList.add(name);
    window.setTimeout(function () { el.classList.remove(name); }, time);
  }
  function landed(el) { lit(landing(el), "landed", 1800); }
  /* What to read on arriving at an element: its heading, or for a word
     explained in the middle of a page, the paragraph it is in. */
  function landing(el) { return headingOf(el) || el.closest(BLOCK) || el; }
  /* The keyboard's place, and a screen reader's, goes along with the page.
     Without this the next Tab would jump back to where the link was. */
  function focusOn(el) {
    if (el.tabIndex < 0 && !el.hasAttribute("tabindex")) {
      el.setAttribute("tabindex", "-1");
      el.addEventListener("blur", function gone() {
        if (doc.activeElement === el) { return; }   /* only the window lost it */
        el.removeEventListener("blur", gone);
        el.removeAttribute("tabindex");
      });
    }
    el.focus({ preventScroll: true });
  }
  function goTo(id) {
    var el = doc.getElementById(id);
    if (!el) { return; }
    reveal(el);
    el.scrollIntoView({ block: "start" });
    landed(el);
    focusOn(landing(el));
  }
  doc.addEventListener("click", function (e) {
    var a = e.target.closest && e.target.closest('a[href^="#"]');
    if (!a || e.ctrlKey || e.metaKey || e.shiftKey) { return; }
    var id = decodeURIComponent(a.getAttribute("href").slice(1));
    /* "Skip to the text" goes to the page being read, not to the top. */
    if (a.id === "skip") { id = current.id; }
    if (!doc.getElementById(id)) { return; }
    e.preventDefault();
    if (a.classList.contains("anchor")) {
      setHash(id);
      var url = location.href;
      try {
        if (navigator.clipboard) { navigator.clipboard.writeText(url).then(function () { say("Link copied"); }, function () { say("Link in the address bar"); }); }
        else { say("Link in the address bar"); }
      } catch (err) { say("Link in the address bar"); }
      landed(doc.getElementById(id));
      return;
    }
    /* A link inside the page is a step you may want to go back from. */
    try {
      steps.push({ el: a, y: window.scrollY });
      history.replaceState({ step: steps.length - 1 }, "", location.href);
      history.pushState(null, "", "#" + id);
    } catch (err) { /* refused */ }
    setToc(false);
    goTo(id);
    userScrolled = true;
    onScroll();
  });
  /* Going back leads to the link one came from, page and keyboard both.
     The browser moves both once more itself after "popstate", so it is
     done again at the "hashchange" that follows. */
  var steps = [];
  var returned = null;
  function stepBack(step) {
    reveal(step.el);
    window.scrollTo(0, step.y);
    focusOn(step.el);
    return doc.activeElement === step.el;
  }
  window.addEventListener("hashchange", function () {
    if (returned) { stepBack(returned); returned = null; } else { goTo(decodeURIComponent(location.hash.slice(1))); }
  });
  window.addEventListener("popstate", function (e) {
    var step = e.state && steps[e.state.step];
    returned = step && stepBack(step) ? step : null;
    if (returned) { window.setTimeout(function () { returned = null; }, 100); return; }
    var id = decodeURIComponent(location.hash.slice(1));
    if (id) { goTo(id); } else { goTo("welcome"); window.scrollTo(0, 0); }
  });
  if (location.hash.length > 1) {
    var start = doc.getElementById(decodeURIComponent(location.hash.slice(1)));
    if (start) {
      window.requestAnimationFrame(function () { goTo(start.id); onScroll(); });
      /* The browser goes there itself once all is loaded, and lets go of
         the focus as it does. */
      window.addEventListener("load", function () {
        window.setTimeout(function () { if (doc.activeElement === doc.body && !userScrolled) { goTo(start.id); } }, 60);
      });
    }
  }

  toTop.addEventListener("click", function () {
    window.scrollTo({ top: 0, behavior: calm() ? "auto" : "smooth" });
    focusOn(headingOf(only ? only.el : places[0].el));
    setHash(only ? only.id : "");
    toc.scrollTop = 0;
  });

  /* Contents on a narrow screen: a button (or the line saying where you
     are) opens it; a link, the shade, or Esc closes it. */
  var tocButton = doc.getElementById("toc-button");
  function setToc(open) {
    doc.body.classList.toggle("toc-open", open);
    tocButton.setAttribute("aria-expanded", open ? "true" : "false");
    /* While it lies over the page, the page behind it is out of reach. */
    [doc.querySelector(".top"), main, toTop, doc.getElementById("skip")].forEach(function (el) { el.inert = open; });
    if (open) { keepInView(current.link); current.link.focus({ preventScroll: true }); }
  }
  function closeToc() {
    if (!doc.body.classList.contains("toc-open")) { return; }
    setToc(false);
    tocButton.focus({ preventScroll: true });
  }
  function narrow() { return window.getComputedStyle(tocButton).display !== "none"; }
  window.addEventListener("resize", function () { if (doc.body.classList.contains("toc-open") && !narrow()) { setToc(false); } });
  tocButton.addEventListener("click", function () { setToc(!doc.body.classList.contains("toc-open")); });
  doc.getElementById("scrim").addEventListener("click", closeToc);
  doc.getElementById("toc-close").addEventListener("click", closeToc);
  doc.getElementById("crumb").addEventListener("click", function (e) {
    /* A click only: with Enter it is the link it says it is. */
    if (!narrow() || e.detail === 0) { return; }
    e.preventDefault();
    e.stopPropagation();
    setToc(true);
  }, true);

  /* Search. The manual is cut into places to find: each chapter's
     opening words, each page's opening (its title, summary and first
     words) and each part of a page (under its own heading). A place
     matches when every word typed is in it; the results list says where
     each is, with the words around the match. The words are marked on the
     page while the search stands, and choosing a result goes to the first
     mark there and makes it flash. */
  var units = [];
  chapters.forEach(function (chapter) {
    var intro = [];
    each(chapter.children, function (n) {
      if (n.tagName === "SECTION" || n.classList.contains("pager") || n.classList.contains("pages")) { return; }
      intro.push(n);
    });
    units.push({ id: chapter.id, nodes: intro, chapter: chapter, title: chapter.guideTitle, intro: true });
    each(chapter.querySelectorAll(":scope > section[id]"), function (s) {
      var h = headingOf(s);
      var pageTitle = h ? titleOf(h) : chapter.guideTitle;
      var head = [];
      each(s.children, function (n) {
        if (!(n.tagName === "SECTION" && n.classList.contains("part"))) { head.push(n); }
      });
      units.push({ id: s.id, nodes: head, chapter: chapter, title: pageTitle, page: pageTitle, pageId: s.id });
      each(s.querySelectorAll(":scope > section.part[id]"), function (part) {
        var ph = headingOf(part);
        units.push({ id: part.id, nodes: [part], chapter: chapter, title: ph ? titleOf(ph) : pageTitle, page: pageTitle, pageId: s.id, part: true });
      });
    });
  });
  units.forEach(function (u) {
    u.text = u.nodes.map(function (n) { return n.textContent; }).join(" ").replace(/\s+/g, " ").trim();
    u.lower = u.text.toLowerCase();
    /* The words after the heading, for the result's preview. */
    u.body = u.text.indexOf(u.title) === 0 ? u.text.slice(u.title.length).trim() : u.text;
    u.bodyLower = u.body.toLowerCase();
  });
  var MOST = 50;

  /* Every heading with a place to link to gets its "#": beside it, not in
     it, so the heading is read as its own words alone. It is no stop for
     Tab; the address follows along while one reads anyway. */
  each(main.querySelectorAll("h2, h3, h4, h5"), function (h) {
    var id = h.id || (h.parentNode.id && h.parentNode.firstElementChild === h ? h.parentNode.id : "");
    if (!id) { return; }
    var a = doc.createElement("a");
    a.className = "anchor";
    a.href = "#" + id;
    a.tabIndex = -1;
    a.setAttribute("aria-label", "Link to " + titleOf(h));
    a.textContent = "#";
    var head = doc.createElement("div");
    head.className = "head head-" + h.tagName.slice(1);
    h.parentNode.insertBefore(head, h);
    head.appendChild(h);
    head.appendChild(a);
  });

  function escapeHtml(s) { return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"); }
  function escapeRe(s) { return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"); }

  function clearMarks() {
    var parents = [];
    each(main.querySelectorAll("mark.hl"), function (m) {
      var p = m.parentNode;
      p.replaceChild(doc.createTextNode(m.textContent), m);
      if (parents.indexOf(p) < 0) { parents.push(p); }
    });
    parents.forEach(function (p) { p.normalize(); });
  }
  function markWords(el, re) {
    var walker = doc.createTreeWalker(el, NodeFilter.SHOW_TEXT, {
      acceptNode: function (n) {
        var p = n.parentNode;
        if (!p || /^(SCRIPT|STYLE|MARK)$/.test(p.nodeName) || p.classList.contains("anchor")) { return NodeFilter.FILTER_REJECT; }
        re.lastIndex = 0;
        return re.test(n.nodeValue) ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_SKIP;
      }
    });
    var nodes = [];
    while (walker.nextNode()) { nodes.push(walker.currentNode); }
    nodes.forEach(function (node) {
      var text = node.nodeValue, frag = doc.createDocumentFragment(), last = 0, m;
      re.lastIndex = 0;
      while ((m = re.exec(text)) !== null) {
        if (m[0].length === 0) { re.lastIndex++; continue; }
        frag.appendChild(doc.createTextNode(text.slice(last, m.index)));
        var mark = doc.createElement("mark");
        mark.className = "hl";
        mark.textContent = m[0];
        frag.appendChild(mark);
        last = m.index + m[0].length;
      }
      frag.appendChild(doc.createTextNode(text.slice(last)));
      node.parentNode.replaceChild(frag, node);
    });
  }
  function snippet(u, words) {
    var text = u.body, lower = u.bodyLower, at = -1;
    words.forEach(function (w) { var i = lower.indexOf(w); if (i >= 0 && (at < 0 || i < at)) { at = i; } });
    if (at < 0) { at = 0; }
    var from = Math.max(0, at - 60), to = Math.min(text.length, at + 160);
    if (from > 0) { var sp = text.indexOf(" ", from); if (sp >= 0 && sp < at) { from = sp + 1; } }
    var piece = (from > 0 ? "… " : "") + text.slice(from, to) + (to < text.length ? " …" : "");
    return escapeHtml(piece).replace(new RegExp("(" + words.map(function (w) { return escapeRe(escapeHtml(w)); }).join("|") + ")", "gi"), "<mark>$1</mark>");
  }

  var panel = doc.getElementById("results-panel");
  var count = doc.getElementById("results-count");
  var hits = [];
  var selected = 0;
  function shown() { return panel.classList.contains("shown"); }
  function setResults(open) {
    if (!open && !shown()) { return; }
    panel.classList.toggle("shown", open);
    input.setAttribute("aria-expanded", open && hits.length ? "true" : "false");
    if (!open) { input.removeAttribute("aria-activedescendant"); tell(""); }
  }
  /* The result Enter goes to. Chosen with the arrow keys it is also told
     to a screen reader; while typing, the line with the number is. */
  function select(i, told) {
    var items = results.querySelectorAll("a.result");
    if (!items.length) { return; }
    selected = (i + items.length) % items.length;
    each(items, function (a, k) { a.classList.toggle("selected", k === selected); a.setAttribute("aria-selected", k === selected ? "true" : "false"); });
    if (told) { tell(""); input.setAttribute("aria-activedescendant", items[selected].id); }
    var a = items[selected], rr = panel.getBoundingClientRect(), ar = a.getBoundingClientRect();
    if (ar.top < rr.top + 30) { panel.scrollTop += ar.top - rr.top - 30; }
    else if (ar.bottom > rr.bottom - 40) { panel.scrollTop += ar.bottom - rr.bottom + 40; }
  }
  function search(query) {
    clearMarks();
    each(toc.querySelectorAll("a"), function (a) { a.classList.remove("dim", "hit"); });
    each(toc.querySelectorAll("li.has-hits"), function (li) { li.classList.remove("has-hits"); });
    hits = [];
    var words = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) { results.innerHTML = ""; count.textContent = ""; setResults(false); return; }
    var re = new RegExp(words.map(escapeRe).join("|"), "gi");
    var inTitle = [], inText = [];
    units.forEach(function (u) {
      if (!words.every(function (w) { return u.lower.indexOf(w) >= 0; })) { return; }
      var t = u.title.toLowerCase();
      (words.every(function (w) { return t.indexOf(w) >= 0; }) ? inTitle : inText).push(u);
    });
    var all = inTitle.concat(inText);
    hits = all.slice(0, MOST);
    var hitIds = {};
    all.forEach(function (u) {
      hitIds[u.pageId || u.id] = true;
      if (u.chapter.tocItem) { u.chapter.tocItem.classList.add("has-hits"); }
    });
    /* Only the places listed are marked, so a short word stays quick. */
    hits.forEach(function (u) { u.nodes.forEach(function (n) { markWords(n, re); }); });
    places.forEach(function (p) {
      if (hitIds[p.id]) { p.link.classList.add("hit"); }
      else if (p.sub || !p.chapter.tocItem.classList.contains("has-hits")) { p.link.classList.add("dim"); }
    });
    results.innerHTML = hits.map(function (u, i) {
      var num = u.chapter.guideNum > 0 ? "Chapter " + u.chapter.guideNum : "Start";
      var where = u.intro ? num : num + " · " + (u.part ? u.page : u.chapter.guideTitle);
      return '<a class="result" role="option" id="result:' + i + '" tabindex="-1" href="#' + escapeHtml(u.id) + '" data-i="' + i + '">' +
        '<span class="where">' + escapeHtml(where) + "</span> " +
        '<span class="title">' + escapeHtml(u.title) + "</span> " +
        '<span class="snippet">' + snippet(u, words) + "</span></a>";
    }).join("");
    count.textContent = !hits.length ? "Nothing in the manual matches that. Try fewer or other words, such as “bevel”, “seam” or “export”."
      : all.length > hits.length ? "The first " + hits.length + " of " + all.length + " places that match"
      : all.length + (all.length === 1 ? " place matches" : " places match");
    panel.classList.toggle("none-found", !hits.length);
    panel.scrollTop = 0;
    setResults(true);
    select(0);
    /* Told once the typing rests, not at every letter. */
    tell(count.textContent + (hits.length ? ". Enter goes to the first, " + hits[0].title + ". The arrow keys choose another." : ""), 700);
  }
  function jump(i) {
    var u = hits[i];
    if (!u) { return; }
    setResults(false);
    input.blur();
    reveal(u.nodes[0]);
    var target = null;
    for (var k = 0; k < u.nodes.length && !target; k++) { target = u.nodes[k].querySelector("mark.hl"); }
    var el = target || u.nodes[0];
    /* The match a third of the way down, but its section's top above the
       reading line, so the contents and the top bar name that section. */
    var at = el.getBoundingClientRect().top + window.scrollY;
    var start = u.nodes[0].getBoundingClientRect().top + window.scrollY;
    var y = Math.max(at - window.innerHeight * 0.3, start - readingLine() + 1);
    window.scrollTo(0, Math.max(0, Math.min(y, at - topBar() - 24)));
    if (target) { lit(target, "flash", 2200); } else { landed(u.nodes[0]); }
    /* Reading goes on at the section's heading; where that is out of
       sight, at the paragraph with the words. */
    var head = landing(u.nodes[0]);
    var top = head.getBoundingClientRect().top;
    focusOn(target && (top < topBar() || top > window.innerHeight) ? landing(target) : head);
    userScrolled = true;
    setHash(u.id);
    onScroll();
  }

  var timer = null;
  input.addEventListener("input", function () {
    window.clearTimeout(timer);
    timer = window.setTimeout(function () { search(input.value); }, 80);
  });
  function clearSearch() {
    window.clearTimeout(timer);
    input.value = "";
    search("");
  }
  input.addEventListener("keydown", function (e) {
    if (e.key === "ArrowDown") { e.preventDefault(); if (!shown()) { search(input.value); select(0, true); } else { select(selected + 1, true); } }
    else if (e.key === "ArrowUp") { e.preventDefault(); if (shown()) { select(selected - 1, true); } }
    else if (e.key === "Enter") {
      e.preventDefault();
      window.clearTimeout(timer);
      if (!shown() || !hits.length) { search(input.value); }
      jump(selected);
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      if (shown() && input.value) { setResults(false); }
      else { clearSearch(); input.blur(); }
    }
  });
  input.addEventListener("focus", function () { if (input.value) { search(input.value); } });
  panel.addEventListener("mousedown", function (e) { e.preventDefault(); });
  results.addEventListener("click", function (e) {
    var a = e.target.closest("a.result");
    if (!a) { return; }
    e.preventDefault();
    e.stopPropagation();
    jump(Number(a.dataset.i));
  }, true);
  results.addEventListener("mousemove", function (e) {
    var a = e.target.closest("a.result");
    if (a && Number(a.dataset.i) !== selected) { select(Number(a.dataset.i)); }
  });
  input.addEventListener("blur", function () { window.setTimeout(function () { setResults(false); }, 120); });

  function toSearch() {
    if (lightbox.classList.contains("open")) { closeLightbox(); }
    setToc(false);
    input.focus();
    input.select();
  }
  doc.addEventListener("keydown", function (e) {
    var typing = /^(INPUT|TEXTAREA|SELECT)$/.test(doc.activeElement && doc.activeElement.tagName);
    if ((e.key === "k" || e.key === "K") && (e.ctrlKey || e.metaKey)) {
      e.preventDefault(); toSearch();
    } else if (e.key === "/" && !typing) {
      e.preventDefault(); toSearch();
    } else if (e.key === "Escape") {
      if (lightbox.classList.contains("open")) { closeLightbox(); }
      else if (doc.body.classList.contains("toc-open")) { closeToc(); }
      else if (!typing && input.value) { clearSearch(); }
    }
  });

  /* Pictures: a real button round each, to see it large with its caption. */
  var lightbox = doc.getElementById("lightbox");
  var big = lightbox.querySelector("img");
  var bigCaption = lightbox.querySelector("p");
  var closeButton = lightbox.querySelector("button");
  var behind = doc.querySelectorAll("#skip, .top, .page, #to-top");
  var opener = null;
  function closeLightbox() {
    lightbox.classList.remove("open");
    lightbox.setAttribute("aria-hidden", "true");
    each(behind, function (el) { el.inert = false; });
    big.removeAttribute("src");
    if (opener) { opener.focus({ preventScroll: true }); opener = null; }
  }
  function openLightbox(button) {
    var img = button.querySelector("img");
    var cap = button.parentNode.querySelector("figcaption");
    opener = button;
    big.src = img.currentSrc || img.src;
    big.alt = cap ? cap.textContent : img.alt;
    bigCaption.textContent = big.alt;
    lightbox.classList.add("open");
    lightbox.setAttribute("aria-hidden", "false");
    each(behind, function (el) { el.inert = true; });
    closeButton.focus({ preventScroll: true });
  }
  each(main.querySelectorAll("figure > img"), function (img) {
    var button = doc.createElement("button");
    button.type = "button";
    button.className = "enlarge";
    button.title = "Click to see it large";
    button.setAttribute("aria-label", "Enlarge picture: " + img.alt);
    img.parentNode.insertBefore(button, img);
    button.appendChild(img);
    button.addEventListener("click", function () { openLightbox(button); });
  });
  lightbox.addEventListener("click", closeLightbox);
}());
