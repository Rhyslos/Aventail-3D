/* Walks the built guide the way somebody without a mouse, or without
   sight, does, in a real browser. tests/browser.rs puts it at the end of
   the page and reads the list it leaves in the page. */
(async function () {
  "use strict";
  var out = [];
  var $ = function (q) { return document.querySelector(q); };
  var all = function (q) { return Array.prototype.slice.call(document.querySelectorAll(q)); };
  var wait = function (ms) { return new Promise(function (go) { setTimeout(go, ms); }); };
  var at = function () { return document.activeElement; };
  var said = function (el) { return (el.getAttribute("aria-label") || el.textContent || "").trim(); };
  function is(what, value) { if (!value) { throw new Error(what); } }
  function key(name, more) {
    at().dispatchEvent(new KeyboardEvent("keydown", Object.assign({ key: name, bubbles: true, cancelable: true }, more)));
  }
  function inView(el) { var r = el.getBoundingClientRect(); return r.bottom > 0 && r.top < innerHeight; }
  async function type(words) {
    $("#guide-search").focus();
    $("#guide-search").value = words;
    $("#guide-search").dispatchEvent(new Event("input", { bubbles: true }));
    await wait(1000);
  }
  async function test(name, f) {
    try { await f(); out.push("ok " + name); } catch (e) { out.push("FAILED " + name + ": " + e.message); }
    if ($("#lightbox.open")) { $("#lightbox").click(); }
    key("Escape"); key("Escape");
    await wait(200);
  }
  /* Without a window the browser draws no frames, so nothing waits for one. */
  window.requestAnimationFrame = function (f) { return setTimeout(f, 0); };
  function scrollPage(y) { window.scrollTo(0, y); window.dispatchEvent(new Event("scroll")); }
  await wait(500);

  await test("a link in the contents takes the keyboard along", async function () {
    var link = $('nav.toc a[href="#chapter-sculpting"]');
    link.focus(); link.click();
    is("the focus is on " + at().tagName + " " + said(at()).slice(0, 40), at().tagName === "H2" && $("#chapter-sculpting").contains(at()));
    is("the heading isn't in view", inView(at()));
  });
  await test("a link in the text takes the keyboard along, and Back brings it home", async function () {
    var link = $('section.topic a[href^="#"]:not(.anchor)');
    link.focus(); link.click();
    var there = document.getElementById(link.getAttribute("href").slice(1));
    is("the focus is on " + at().tagName, at() !== link && (there.contains(at()) || at().contains(there)));
    $('nav.toc a[href="#chapter-uvs"]').click();
    history.back();
    await wait(300);
    /* On a narrow window the contents are closed: then to the place. */
    is("Back didn't lead to the contents", innerWidth <= 920 ? $("main").contains(at()) : said(at()) === said($('nav.toc a[href="#chapter-uvs"]')));
    history.back();
    await wait(300);
    is("Back left the focus on " + at().tagName, at() === link);
  });
  await test("a word explained in the middle of a page is read from its paragraph", async function () {
    location.hash = "#concepts-mipmaps";
    await wait(300);
    is("the focus is on " + at().tagName, at().contains($("#concepts-mipmaps")) && /^(P|LI)$/.test(at().tagName));
  });
  await test("the first stop skips to the page being read", async function () {
    var first = $("a[href], button, input");
    is("the first stop is " + said(first), /skip/i.test(said(first)));
    first.focus(); first.click();
    is("the focus is on " + at().tagName, $("main").contains(at()));
  });
  await test("search is told as a field with a list", async function () {
    var field = $("#guide-search");
    is("no combobox", field.getAttribute("role") === "combobox");
    is("told as open before anything is typed", field.getAttribute("aria-expanded") === "false");
    await type("bevel edges");
    var list = document.getElementById(field.getAttribute("aria-controls"));
    is("no list", list.getAttribute("role") === "listbox" && field.getAttribute("aria-expanded") === "true");
    is("something in the list is no option", Array.prototype.every.call(list.children, function (o) { return o.getAttribute("role") === "option" && o.id; }));
    is("the results are stops for Tab", Array.prototype.every.call(list.children, function (o) { return o.tabIndex === -1; }));
    var status = all('[role="status"]').map(said).join(" ");
    is("the number isn't told: " + status, /\d+ (of \d+ )?places/.test(status));
  });
  await test("the arrow keys tell the chosen result, and Enter goes there", async function () {
    await type("bevel edges");
    key("ArrowDown");
    var chosen = document.getElementById($("#guide-search").getAttribute("aria-activedescendant"));
    is("the chosen result isn't told", chosen && chosen.getAttribute("aria-selected") === "true");
    is("two are chosen", all('#results [aria-selected="true"]').length === 1);
    var id = chosen.getAttribute("href").slice(1);
    key("Enter");
    await wait(100);
    is("the focus is on " + at().tagName, document.getElementById(id).contains(at()));
    is("what has the focus isn't in view", inView(at()));
  });
  await test("a search without a find says so", async function () {
    await type("xyzzyplugh");
    is("nothing told", all('[role="status"]').some(function (s) { return /nothing/i.test(s.textContent); }));
    is("told as an open list", $("#guide-search").getAttribute("aria-expanded") === "false");
  });
  await test("headings are read as their own words", async function () {
    var links = all("main :is(h1, h2, h3, h4, h5, h6) .anchor");
    is(links.length + " headings hold their own link", !links.length);
    var anchors = all("main .anchor");
    is("no links to headings", anchors.length > 500);
    is("a link to a heading doesn't name it", anchors.every(function (a) { return said(a) === "Link to " + said(a.parentNode.firstElementChild); }));
    is("links to headings are stops for Tab", anchors.every(function (a) { return a.tabIndex === -1; }));
  });
  await test("a picture is a button, and large it holds the keyboard", async function () {
    is("a picture is told as a button itself", !all('main img[role="button"], main img[tabindex]').length);
    var button = $("main figure button");
    is("no name", /^Enlarge picture: ./.test(said(button)));
    button.focus(); button.click();
    var box = $("#lightbox");
    is("the focus is outside the large picture", box.contains(at()));
    is("the page behind can still be reached", $(".page").inert && $(".top").inert);
    is("the large picture has no words", box.querySelector("img").alt.length > 5);
    key("Escape");
    is("the focus didn't come back", at() === button);
    is("the page stays out of reach", !$(".page").inert);
  });
  await test("one page at a time", async function () {
    $('nav.toc a[href="#bevel"]').click();
    var button = $("#one-page");
    button.click();
    var open = function () { return all("section.topic").filter(function (s) { return !s.hasAttribute("hidden"); }).map(function (s) { return s.id; }).join(); };
    is("shown: " + open(), open() === "bevel" && button.getAttribute("aria-pressed") === "true");
    var levels = all("h1, h2, h3").filter(function (h) { return h.getClientRects().length && !h.closest("[hidden]"); }).map(function (h) { return h.tagName; }).join();
    is("its headings are " + levels, levels === "H1,H2,H3");
    $('#bevel a[href="#concepts-mesh-basics"]').click();
    is("a link shows " + open(), open() === "concepts" && $("#concepts").contains(at()));
    await type("lathe");
    key("Enter");
    await wait(100);
    is("a result shows " + open(), open().split(",").length === 1 && document.getElementById(open()).contains(at()));
    $(".single-pager .next").click();
    is("the next page isn't read", $("main").contains(at()) && /^H[23]$/.test(at().tagName));
    button.click();
    is("the rest didn't come back", !all("section[hidden]").length);
  });
  await test("one page can be printed alone, and all comes back", async function () {
    $('nav.toc a[href="#groove"]').click();
    var printed = "";
    window.print = function () {
      printed = all("section.topic:not([hidden])").map(function (s) { return s.id; }).join();
      window.dispatchEvent(new Event("afterprint"));
    };
    $("#print-page").click();
    await wait(6000);
    is("printed: " + printed.slice(0, 80), printed === "groove");
    is("the rest didn't come back", !all("section[hidden]").length);
  });
  await test("nothing is a stop for Tab while it can't be seen", async function () {
    scrollPage(3000);
    await wait(300);
    is("no button to the top", getComputedStyle($("#to-top")).visibility === "visible");
    scrollPage(0);
    await wait(300);
    is("the button to the top", getComputedStyle($("#to-top")).visibility === "hidden");
  });
  await test("nothing is written with small letters", async function () {
    var small = all("body *").filter(function (e) { return e.firstChild && e.firstChild.nodeType === 3 && e.firstChild.nodeValue.trim() && !/^(SCRIPT|STYLE)$/.test(e.tagName) && parseFloat(getComputedStyle(e).fontSize) < 12; });
    is(small.length + " places under 12 points, such as " + (small[0] && small[0].outerHTML.slice(0, 80)), !small.length);
  });
  await test("what scrolls sideways is a stop for Tab with a name", async function () {
    var wide = all(".table-wrap, pre").filter(function (s) { return s.scrollWidth > s.clientWidth + 1; });
    is(wide.length + " of them can't be reached", wide.every(function (s) { return s.tabIndex === 0 && said(s); }));
  });
  await test("the page never scrolls sideways", async function () {
    is(document.documentElement.scrollWidth + " wide in " + innerWidth, document.documentElement.scrollWidth <= innerWidth + 1);
  });
  if (innerWidth <= 920) {
    await test("on a narrow window the contents hold the keyboard", async function () {
      var button = $("#toc-button");
      button.focus(); button.click();
      is("the focus is on " + at().tagName, $("#toc").contains(at()));
      is("the page behind can still be reached", $("main").inert);
      is("no button to close it", getComputedStyle($("#toc-close")).display !== "none");
      key("Escape");
      is("the focus didn't come back", at() === button && !$("main").inert);
    });
  }
  if (innerHeight <= 480) {
    await test("on a low window the bar scrolls away", async function () {
      scrollPage(3000);
      await wait(200);
      is("it covers the page", $(".top").getBoundingClientRect().bottom <= 0);
    });
  }
  var list = document.createElement("pre");
  list.id = "browser-test";
  list.textContent = "\n" + out.join("\n") + "\n";
  document.body.appendChild(list);
}());
