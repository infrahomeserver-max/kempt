'use strict';
/* The PDF tab. Loaded the first time a PDF is opened (see openPdf in index.html), so it adds nothing to starting Kempt.
   Pages are drawn here by a bundled page-drawing library (/pdf/lib.mjs); every edit is done by the program (src/pdf.rs) on a working copy, and the
   page shows the new version. Marks (text, highlights, shapes, drawings, pictures) wait on the page until they are written into the file. */
(() => {
  Object.assign(IC, {
    rotr: '<rect x="7" y="11" width="9" height="10" rx="1.5"/><path d="M6 8a7 7 0 0 1 12-1.5"/><path d="M18.500 2.500v4.200h-4.200"/>',
    rotl: '<rect x="8" y="11" width="9" height="10" rx="1.5"/><path d="M18 8a7 7 0 0 0-12-1.500"/><path d="M5.500 2.500v4.200h4.200"/>',
    merge: '<rect x="3" y="3" width="7" height="8" rx="1.5"/><rect x="14" y="3" width="7" height="8" rx="1.5"/><path d="M12 14v6M9 17l3 3 3-3"/>',
    extract: '<rect x="3" y="3" width="11" height="18" rx="1.5"/><path d="M10 12h11M17 8l4 4-4 4"/>',
    pictin: '<rect x="3" y="5" width="14" height="14" rx="2"/><circle cx="8" cy="10" r="1.400"/><path d="M4 17l4-4 3 3 2-2 4 3"/><path d="M19 2v6M16 5h6"/>',
    pictout: '<rect x="3" y="3" width="14" height="14" rx="2"/><circle cx="8" cy="8" r="1.400"/><path d="M4 15l4-4 3 3 2-2 4 3"/><path d="M19 11v9M16 17l3 3 3-3"/>',
    drop: '<path d="M12 3s6 6.500 6 11a6 6 0 0 1-12 0c0-4.500 6-11 6-11z"/>',
    redact: '<path d="M4 6h16M4 18h16"/><rect x="4" y="10" width="16" height="4" rx="1" fill="currentColor"/>',
    compare: '<rect x="2" y="4" width="8" height="16" rx="1.500"/><rect x="14" y="4" width="8" height="16" rx="1.500"/><path d="M5 9h2M5 13h2M17 9h2M17 13h2"/>',
    split: '<path d="M12 3v18"/><rect x="3" y="5" width="6" height="14" rx="1.5"/><rect x="15" y="5" width="6" height="14" rx="1.5"/>',
    stamp: '<path d="M8 14h8v3H8zM12 14V9a3 3 0 1 0-3-3"/><path d="M5 21h14"/>',
    zip: '<path d="M4 8l4 4-4 4M20 8l-4 4 4 4M10 12h4"/>',
    pgs: '<rect x="6" y="3" width="12" height="18" rx="2"/><path d="M9 8h6M9 12h6M9 16h3"/>',
    zin: '<circle cx="11" cy="11" r="6"/><path d="M20 20l-4.5-4.5M11 8v6M8 11h6"/>',
    zout: '<circle cx="11" cy="11" r="6"/><path d="M20 20l-4.5-4.5M8 11h6"/>',
    lockp: '<rect x="4" y="10" width="16" height="11" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/>',
    cover: '<rect x="4" y="6" width="16" height="12" rx="1.5" fill="currentColor" stroke="none" opacity=".85"/>',
    pict: '<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="1.6"/><path d="M4 18l5-5 4 4 3-3 4 4"/>',
  });
  const CSS = `
.pd { height:100%; display:flex; flex-direction:column; min-height:0; outline:none; }
.pd-bar { display:flex; flex-wrap:wrap; gap:6px 4px; align-items:center; padding:8px 10px; border-bottom:1px solid var(--border); background:var(--bg2); }
.pd-bar .sep { width:1px; height:26px; background:var(--border); margin:0 6px; }
.pd-bar button { display:inline-flex; align-items:center; gap:6px; height:var(--h); padding:0 10px; }
.pd-bar button.ib { width:var(--h); padding:0; justify-content:center; }
.pd-bar button.on { background:var(--accent); color:var(--accent-fg); border-color:transparent; }
.pd-bar .sp { flex:1; }
.pd-bar input[type=search], .pd-bar input.pd-q { height:var(--h); width:130px; font:inherit; font-size:13px; color:var(--fg); background:var(--bg); border:1px solid var(--border); border-radius:6px; padding:0 10px; }
.pd-bar input[type=color] { width:var(--h); height:var(--h); padding:2px; border:1px solid var(--border); border-radius:6px; background:var(--bg); }
.pd-bar select { height:var(--h); }
.pd-bar .lbl { color:var(--fg-dim); font-size:12.5px; margin:0 2px 0 4px; }
.pd-body { flex:1; display:flex; min-height:0; }
.pd-th { width:176px; flex:none; overflow:auto; padding:12px 12px 24px; border-right:1px solid var(--border); background:var(--bg); }
.pd-t { position:relative; margin:0 0 14px; padding:6px; border:2px solid transparent; border-radius:8px; cursor:pointer; text-align:center; }
.pd-t:hover { background:var(--bg-hover); }
.pd-t.sel { border-color:var(--accent); background:color-mix(in srgb, var(--accent) 12%, var(--bg)); }
.pd-t.cur .n { color:var(--accent); font-weight:600; }
.pd-t.over { box-shadow:0 -3px 0 var(--accent); }
.pd-t canvas { display:block; margin:0 auto; background:#fff; box-shadow:0 1px 4px rgba(0,0,0,.35); max-width:100%; }
.pd-t .n { font-size:12.5px; color:var(--fg-dim); margin-top:5px; }
.pd-main { flex:1; overflow:auto; background:var(--bg3); padding:18px 0 40px; position:relative; }
.pd-pg { position:relative; margin:0 auto 16px; background:#fff; box-shadow:0 2px 10px rgba(0,0,0,.4); }
.pd-pg canvas { display:block; position:absolute; inset:0; width:100%; height:100%; }
.pd-pg .textLayer { position:absolute; inset:0; overflow:clip; line-height:1; text-align:initial; transform-origin:0 0; --min-font-size:1; --total-scale-factor:var(--scale-factor); }
.pd-pg .textLayer :is(span,br) { color:transparent; position:absolute; white-space:pre; cursor:text; transform-origin:0% 0%; }
.pd-pg .textLayer span.hit { background:rgba(255,214,0,.55); border-radius:2px; }
.pd-pg .textLayer ::selection { background:rgba(40,120,255,.35); }
.pd-pg svg.ov { position:absolute; inset:0; width:100%; height:100%; pointer-events:none; } .pd-pg svg.ov [data-m] { pointer-events:auto; } .pd-pg.tool svg.ov { pointer-events:auto; }
.pd-pg.tool .textLayer { pointer-events:none; }
.pd-pg.tool svg.ov { cursor:crosshair; }
.pd-pg svg.ov [data-m] { cursor:pointer; }
.pd-pg svg.ov .selm { outline:2px dashed var(--accent); }
.pd-pg .ted { position:absolute; z-index:5; min-width:80px; background:rgba(255,255,255,.92); color:#000; border:1px solid var(--accent); border-radius:3px; padding:0 2px; font-family:Helvetica,Arial,sans-serif; line-height:1.2; outline:none; white-space:pre; }
.pd-foot { display:flex; gap:14px; align-items:center; padding:6px 12px; border-top:1px solid var(--border); color:var(--fg-dim); font-size:12.5px; background:var(--bg2); }
.pd-foot .sp { flex:1; }
.pd-foot .wait { color:var(--warn); }
.pd-msg { margin:80px auto; max-width:420px; text-align:center; color:var(--fg-dim); }
.modal.pd-dlg { width:min(440px,94vw); } .pd-dlg .body { display:flex; flex-direction:column; gap:12px; } .pd-dlg .body .body { padding:0; overflow:visible; }
.pd-dlg label { display:flex; flex-direction:column; gap:4px; font-size:12.5px; color:var(--fg-dim); }
.pd-dlg label.r input[type=number] { width:80px; } .pd-dlg label.r input[type=text] { flex:1; width:auto; min-width:0; } .pd-dlg label.r { white-space:nowrap; flex-direction:row; align-items:center; gap:8px; color:var(--fg); font-size:13px; }
.pd-dlg input[type=text], .pd-dlg input[type=number], .pd-dlg input[type=password], .pd-dlg select { height:var(--h); min-height:var(--h); flex:none; width:100%; box-sizing:border-box; font:inherit; font-size:13px; color:var(--fg); background:var(--bg); border:1px solid var(--border); border-radius:6px; padding:0 10px; width:100%; }
.pd-dlg .row2 { display:grid; grid-template-columns:1fr 1fr; gap:10px; }
.pd-dlg p { margin:0; color:var(--fg-dim); font-size:12.5px; }
.pd-dlg .fl { display:flex; align-items:center; gap:8px; padding:6px 10px; border:1px solid var(--border); border-radius:6px; font-size:13px; }
.pd-dlg .fl span { flex:1; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
`;
  const st = document.createElement('style'); st.textContent = CSS; document.head.appendChild(st);

  let LIB = null;
  const lib = () => LIB || (LIB = import('/pdf/lib.mjs').then(m => { m.GlobalWorkerOptions.workerSrc = '/pdf/worker.mjs'; return m; }));
  const NS = 'http://www.w3.org/2000/svg';
  const sv = (t, a) => { const n = document.createElementNS(NS, t); for (const k in a) n.setAttribute(k, a[k]); return n; };
  const baseName = p => p.split(/[\\/]/).pop();
  const human = b => b >= 1048576 ? (b / 1048576).toFixed(1) + ' MB' : b >= 1024 ? Math.round(b / 1024) + ' KB' : b + ' B';
  const paper = (w, h) => {
    const near = (a, b) => Math.abs(a - b) < 4, [s, l] = w < h ? [w, h] : [h, w];
    if (near(s, 595) && near(l, 842)) return 'A4'; if (near(s, 612) && near(l, 792)) return 'Letter'; if (near(s, 420) && near(l, 595)) return 'A5'; if (near(s, 842) && near(l, 1191)) return 'A3';
    return `${Math.round(w * 25.4 / 72)} × ${Math.round(h * 25.4 / 72)} mm`;
  };
  const u8b64 = u8 => { let s = ''; for (let i = 0; i < u8.length; i += 0x8000) s += String.fromCharCode.apply(null, u8.subarray(i, i + 0x8000)); return btoa(s); };
  const TOOLS = [['sel', 'cursor', 'Select (drag over text to copy it; click a mark, Delete removes it)'], ['text', 'textt', 'Text'], ['highlight', 'hl', 'Highlight'], ['draw', 'pent', 'Draw'], ['rect', 'rrectt', 'Rectangle'], ['ellipse', 'ellt', 'Ellipse'],
    ['arrow', 'arrowt', 'Arrow'], ['line', 'linet', 'Line'], ['cover', 'cover', 'White box (paints over; the text underneath stays in the file)'], ['redact', 'redact', 'Redact box (black; use the Redact button to remove the text under it for good)'], ['image', 'pict', 'Picture or signature']];

  class PdfTab {
    constructor(path, vaultData) {
      this.vaultData = vaultData || null; this.kind = 'pdf'; this.path = path; this.name = baseName(path); this.icon = FI.ic(path, 14);
      this.id = null; this.s = null; this.doc = null; this.scale = 1; this.fit = true; this.ver = 0; this.savedVer = 0; this.cur = 1; this.sel = new Set([1]); this.marks = []; this.msel = -1;
      this.tool = null; this.opt = { color: '#d92b2b', hcolor: '#ffe14d', width: 2, size: 16 }; this.texts = {}; this.hits = ''; this.hitPages = []; this.dead = false;
      this.panel = el('div', 'panel'); this.panel.innerHTML = `<div class="pd" tabindex="0"><div class="pd-msg">Opening ${esc(this.name)}…</div></div>`;
      this.root = this.panel.firstChild;
      this.open('');
    }
    title() { return this.name; }
    tooltip() { return this.path; }
    unsaved() { return !!this.id && (this.ver !== this.savedVer || this.marks.length > 0 || (this.s && this.s.protect && this.savedProt !== true)); }
    onShow() { const sb = document.getElementById('sb-path'); if (sb) sb.textContent = this.path; this.foot(); }
    dispose() { this.dead = true; if (this.id) api('pdf/close', { id: this.id }).catch(() => { }); try { this.doc && this.doc.destroy(); } catch (_) { } if (this.io) this.io.disconnect(); }

    async open(password) {
      try {
        const r = await api('pdf/open', this.vaultData ? { name: this.name, data: this.vaultData, password } : { path: this.path, password });
        this.id = r.id; this.s = r; this.ver = r.version; this.savedVer = r.version; this.build(); await this.reload(true);
      } catch (e) {
        if (e.message === 'password') {
          const pw = await modal('This PDF has a password', `<div class="pd-dlg"><div class="body"><p>${esc(this.name)} is protected. Enter its password.</p><input type="password" class="pw" autocomplete="off" aria-label="Password"></div></div>`, [{ label: 'Cancel', value: null }, { label: 'Open', primary: true, value: m => m.querySelector('.pw').value }], { cls: 'pd-dlg' });
          if (pw) return this.open(pw);
          this.root.innerHTML = `<div class="pd-msg">This PDF needs its password to open.<br><br><button class="pw-again primary">Enter the password</button></div>`; this.root.querySelector('.pw-again').onclick = () => this.open('');
        } else this.root.innerHTML = `<div class="pd-msg">${esc(e.message)}</div>`;
      }
    }
    build() {
      const b = (k, i, t) => `<button class="pd-k ib" data-k="${k}" title="${esc(t)}" aria-label="${esc(t)}">${ic(i, 16)}</button>`;
      this.root.innerHTML = `
      <div class="pd-bar" role="toolbar" aria-label="PDF actions">
        ${b('save', 'save', 'Save as a new file next to the original (the original is never changed)')}${b('undo', 'undo', 'Undo the last change (Ctrl+Z)')}<span class="sep"></span>
        ${b('rotl', 'rotl', 'Turn the selected pages left')}${b('rotr', 'rotr', 'Turn the selected pages right')}${b('del', 'trash', 'Delete the selected pages')}${b('blank', 'filenew', 'Insert a blank page after the current one')}<span class="sep"></span>
        ${b('merge', 'merge', 'Merge: join other PDF files to this one')}${b('extract', 'extract', 'Extract: save the selected pages as a new PDF')}${b('split', 'split', 'Split: cut this PDF into several files')}${b('crop', 'crop', 'Crop: trim the margins of the selected pages')}<span class="sep"></span>
        ${b('pics', 'pictin', 'Pictures in: add pictures as new pages')}${b('topics', 'pictout', 'Pictures out: save the selected pages as PNG pictures')}<span class="sep"></span>
        ${b('wm', 'drop', 'Watermark: a text or a picture across the pages')}${b('nums', 'hash', 'Page numbers')}${b('redact', 'redact', 'Redact: black boxes that remove the text under them for good')}${b('info', 'info', 'Details: title, author and file information')}${b('zip', 'zip', 'Make the file smaller')}${b('pw', 'lockp', 'Password: set or remove it')}<span class="sep"></span>
        ${b('txt', 'pgs', 'Save the text of the document as a .txt file')}${b('copy', 'copy', 'Copy all the text of the document')}${b('compare', 'compare', 'Compare this PDF with another one')}<span class="sep"></span>
        <input type="search" class="pd-q" placeholder="Find" aria-label="Find in this PDF" spellcheck="false">${b('fp', 'prev', 'Previous page with a match')}${b('fn', 'next', 'Next page with a match')}
        <span class="sp"></span>${b('zout', 'zout', 'Zoom out')}<span class="zv" style="min-width:46px;text-align:center"></span>${b('zin', 'zin', 'Zoom in')}${b('zfit', 'columns', 'Fit the page to the window width')}
      </div>
      <div class="pd-bar pd-tools" role="toolbar" aria-label="Marks"><span class="lbl">Mark up</span>
        ${TOOLS.map(([k, i, t]) => `<button class="pd-tool ib" data-t="${k}" title="${esc(t)}" aria-label="${esc(t)}" aria-pressed="false">${ic(i, 16)}</button>`).join('')}<span class="sep"></span>
        <span class="lbl o-c">Colour</span><input type="color" class="o-c" value="${this.opt.color}" aria-label="Colour">
        <span class="lbl o-w">Line</span><select class="o-w" aria-label="Line width">${[1, 2, 3, 5, 8].map(w => `<option value="${w}"${w === 2 ? ' selected' : ''}>${w} pt</option>`).join('')}</select>
        <span class="lbl o-s">Text size</span><select class="o-s" aria-label="Text size">${[10, 12, 14, 16, 20, 24, 32, 48].map(w => `<option value="${w}"${w === 16 ? ' selected' : ''}>${w} pt</option>`).join('')}</select>
        <span class="sp"></span><span class="mw" hidden></span><button class="pd-apply primary" hidden>Put the marks in the file</button>
      </div>
      <div class="pd-body"><aside class="pd-th" aria-label="Pages"></aside><main class="pd-main" tabindex="-1"></main></div>
      <div class="pd-foot"><span class="f-pg"></span><span class="f-sz"></span><span class="f-by"></span><span class="sp"></span><span class="wait"></span></div>`;
      const R = this.root; this.th = R.querySelector('.pd-th'); this.main = R.querySelector('.pd-main');
      R.querySelectorAll('.pd-k').forEach(x => x.onclick = () => this.act(x.dataset.k));
      R.querySelectorAll('.pd-tool').forEach(x => x.onclick = () => this.setTool(this.tool === x.dataset.t ? null : x.dataset.t));
      R.querySelector('input.o-c').oninput = e => { this[this.tool === 'highlight' ? 'hopt' : 'copt'](e.target.value); };
      R.querySelector('select.o-w').onchange = e => { this.opt.width = +e.target.value; };
      R.querySelector('select.o-s').onchange = e => { this.opt.size = +e.target.value; };
      R.querySelector('.pd-apply').onclick = () => this.flush();
      const q = R.querySelector('.pd-q'); q.oninput = () => this.find(q.value, 0); q.onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); this.find(q.value, e.shiftKey ? -1 : 1); } };
      this.main.addEventListener('wheel', e => { if (e.ctrlKey) { e.preventDefault(); this.zoom(e.deltaY < 0 ? 1.1 : 1 / 1.1); } }, { passive: false });
      this.main.addEventListener('scroll', () => this.onScroll());
      R.addEventListener('keydown', e => this.onKey(e));
      new ResizeObserver(() => { if (this.fit && this.doc) this.fitWidth(); }).observe(this.main);
      this.setTool(null);
    }
    copt(v) { this.opt.color = v; if (this.msel >= 0 && this.marks[this.msel] && this.marks[this.msel].type !== 'highlight') { this.marks[this.msel].color = v; this.drawMarks(); } }
    hopt(v) { this.opt.hcolor = v; }
    setTool(t) {
      this.tool = t; this.msel = -1;
      this.root.querySelectorAll('.pd-tool').forEach(x => { const on = x.dataset.t === t; x.classList.toggle('on', on); x.setAttribute('aria-pressed', on); });
      const show = (c, v) => this.root.querySelectorAll('.' + c).forEach(x => x.hidden = !v);
      show('o-c', !!t && t !== 'sel' && t !== 'image'); show('o-w', ['draw', 'rect', 'ellipse', 'arrow', 'line'].includes(t)); show('o-s', t === 'text');
      this.root.querySelector('input.o-c').value = t === 'highlight' ? this.opt.hcolor : this.opt.color;
      this.main.querySelectorAll('.pd-pg').forEach(p => p.classList.toggle('tool', !!t && t !== 'sel'));
      if (t === 'image') this.pickImage();
      this.drawMarks();
    }

    // ---- showing pages
    async reload(first) {
      const keep = this.main.scrollTop;
      const L = await lib();
      const buf = await (await fetch(`/pdf/bytes?t=${encodeURIComponent(TOKEN)}&id=${this.id}&v=${this.ver}`)).arrayBuffer();
      if (this.dead) return;
      const old = this.doc; this.doc = await L.getDocument({ data: buf, isEvalSupported: false, useSystemFonts: false }).promise; try { old && old.destroy(); } catch (_) { }
      this.texts = {};
      this.cur = Math.min(this.cur, this.s.pages); this.sel = new Set([...this.sel].filter(n => n <= this.s.pages)); if (!this.sel.size) this.sel.add(this.cur);
      if (this.fit) this.calcFit(); this.layout();
      if (!first) this.main.scrollTop = keep;
      this.foot();
    }
    calcFit() { const w = this.s.sizes[0] ? this.s.sizes.reduce((a, b) => Math.max(a, b[0]), 0) : 612; this.scale = Math.max(.25, Math.min(4, (this.main.clientWidth - 56) / w)); }
    fitWidth() { const was = this.scale; this.calcFit(); if (Math.abs(was - this.scale) > .005) this.layout(); }
    zoom(f) { this.fit = false; this.scale = Math.max(.25, Math.min(5, this.scale * f)); this.layout(); }
    layout() {
      const { main, th } = this; const keepPg = this.cur;
      if (this.io) this.io.disconnect(); if (this.io2) this.io2.disconnect();
      main.innerHTML = ''; th.innerHTML = '';
      this.io = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) this.draw(e.target); }), { root: main, rootMargin: '700px 0px' });
      this.io2 = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) this.thumb(e.target); }), { root: th, rootMargin: '400px 0px' });
      this.s.sizes.forEach(([w, h], i) => {
        const n = i + 1, p = el('div', 'pd-pg'); p.dataset.n = n; p.style.width = w * this.scale + 'px'; p.style.height = h * this.scale + 'px'; p.style.setProperty('--scale-factor', this.scale);
        p.innerHTML = `<canvas></canvas><div class="textLayer"></div>`;
        const ov = sv('svg', { class: 'ov', viewBox: `0 0 ${w} ${h}`, preserveAspectRatio: 'none' }); p.appendChild(ov); this.wire(p, ov, n, w, h);
        p.classList.toggle('tool', !!this.tool && this.tool !== 'sel'); main.appendChild(p); this.io.observe(p);
        const t = el('div', 'pd-t' + (this.sel.has(n) ? ' sel' : '') + (n === this.cur ? ' cur' : '')); t.dataset.n = n; t.draggable = true;
        const tw = 128, ts = tw / Math.max(w, 1); t.dataset.ts = ts; t.innerHTML = `<canvas width="${Math.round(w * ts)}" height="${Math.round(h * ts)}" style="width:${Math.round(w * ts)}px;height:${Math.round(h * ts)}px"></canvas><div class="n">${n}</div>`;
        this.wireThumb(t, n); th.appendChild(t); this.io2.observe(t);
      });
      this.root.querySelector('.zv').textContent = Math.round(this.scale * 100) + '%';
      this.drawMarks(); this.goto(keepPg, true);
    }
    async draw(p) {
      const n = +p.dataset.n, key = this.ver + ':' + this.scale + ':' + devicePixelRatio; if (p._k === key) return; p._k = key;
      try {
        const page = await this.doc.getPage(n), vp = page.getViewport({ scale: this.scale }), dpr = devicePixelRatio || 1, c = p.querySelector('canvas');
        c.width = Math.round(vp.width * dpr); c.height = Math.round(vp.height * dpr);
        await page.render({ canvasContext: c.getContext('2d'), viewport: vp, transform: dpr !== 1 ? [dpr, 0, 0, dpr, 0, 0] : null }).promise;
        const tl = p.querySelector('.textLayer'); tl.innerHTML = ''; const L = await lib();
        await new L.TextLayer({ textContentSource: page.streamTextContent(), container: tl, viewport: vp }).render(); this.mark(p);
      } catch (e) { if (!this.dead && !/cancel|destroy/i.test(e.message || '')) console.warn('page', n, e); p._k = ''; }
    }
    async thumb(t) {
      if (t._d === this.ver) return; t._d = this.ver; const n = +t.dataset.n;
      try { const page = await this.doc.getPage(n), c = t.querySelector('canvas'), vp = page.getViewport({ scale: +t.dataset.ts }); await page.render({ canvasContext: c.getContext('2d'), viewport: vp }).promise; } catch (_) { t._d = -1; }
    }
    onScroll() {
      const mid = this.main.scrollTop + this.main.clientHeight / 3; let best = 1;
      for (const p of this.main.children) { if (p.offsetTop <= mid) best = +p.dataset.n; else break; }
      if (best !== this.cur) { this.cur = best; this.th.querySelectorAll('.pd-t').forEach(t => t.classList.toggle('cur', +t.dataset.n === best)); const t = this.th.querySelector(`.pd-t[data-n="${best}"]`); if (t) { const r = t.getBoundingClientRect(), q = this.th.getBoundingClientRect(); if (r.top < q.top || r.bottom > q.bottom) t.scrollIntoView({ block: 'nearest' }); } this.foot(); }
    }
    goto(n, instant) { const p = this.main.querySelector(`.pd-pg[data-n="${n}"]`); if (p) { this.main.scrollTop = p.offsetTop - 12; this.cur = n; } this.foot(); }
    foot() {
      if (!this.s || !this.root.querySelector('.f-pg')) return; const sz = this.s.sizes[this.cur - 1] || [0, 0], R = this.root;
      R.querySelector('.f-pg').textContent = `Page ${this.cur} of ${this.s.pages}`; R.querySelector('.f-sz').textContent = paper(sz[0], sz[1]); R.querySelector('.f-by').textContent = human(this.s.bytes);
      const w = this.marks.length, ap = R.querySelector('.pd-apply');
      R.querySelector('.wait').textContent = w ? `${w} mark${w === 1 ? '' : 's'} not in the file yet` : (this.s.protect ? 'A password will be set when you save' : ''); ap.hidden = !w;
      R.querySelector('[data-k="undo"]').disabled = !(w || this.s.undo);
    }
    wireThumb(t, n) {
      t.onclick = e => {
        if (e.shiftKey && this.last) { const [a, b] = [Math.min(this.last, n), Math.max(this.last, n)]; this.sel = new Set(); for (let i = a; i <= b; i++) this.sel.add(i); }
        else if (e.ctrlKey || e.metaKey) { this.sel.has(n) && this.sel.size > 1 ? this.sel.delete(n) : this.sel.add(n); this.last = n; } else { this.sel = new Set([n]); this.last = n; }
        this.th.querySelectorAll('.pd-t').forEach(x => x.classList.toggle('sel', this.sel.has(+x.dataset.n))); this.goto(n);
      };
      t.ondragstart = e => { if (!this.sel.has(n)) { this.sel = new Set([n]); this.th.querySelectorAll('.pd-t').forEach(x => x.classList.toggle('sel', this.sel.has(+x.dataset.n))); } e.dataTransfer.setData('text/plain', 'pdf-pages'); e.dataTransfer.effectAllowed = 'move'; };
      t.ondragover = e => { e.preventDefault(); t.classList.add('over'); }; t.ondragleave = () => t.classList.remove('over');
      t.ondrop = e => { e.preventDefault(); t.classList.remove('over'); this.move([...this.sel], n); };
    }
    async move(pages, before) {
      const total = this.s.pages, mv = [...pages].sort((a, b) => a - b), rest = []; for (let i = 1; i <= total; i++) if (!mv.includes(i)) rest.push(i);
      const at = rest.findIndex(x => x >= before); const idx = at < 0 ? rest.length : at; const order = [...rest.slice(0, idx), ...mv, ...rest.slice(idx)];
      if (order.every((v, i) => v === i + 1)) return; await this.op({ op: 'reorder', order }); this.sel = new Set(mv.map(v => order.indexOf(v) + 1));
      this.th.querySelectorAll('.pd-t').forEach(x => x.classList.toggle('sel', this.sel.has(+x.dataset.n)));
    }

    // ---- marks
    wire(p, ov, n, w, h) {
      const at = e => { const r = ov.getBoundingClientRect(); return [(e.clientX - r.left) / r.width * w, (e.clientY - r.top) / r.height * h]; };
      ov.addEventListener('pointerdown', e => {
        if (e.button) return; const t = this.tool; if (!t) return;
        const [x, y] = at(e);
        if (t === 'sel') { const m = e.target.closest('[data-m]'); this.msel = m ? +m.dataset.m : -1; this.drawMarks(); return; }
        e.preventDefault(); ov.setPointerCapture(e.pointerId);
        if (t === 'text') { this.textAt(p, n, x, y); return; }
        if (t === 'image') { if (!this.img) return; const iw = this.img.iw, ih = this.img.ih; this.drag = { page: n, type: 'image', x, y, x0: x, y0: y, w: 0, h: 0, ratio: ih / iw, ov, at, w2: w, h2: h }; return; }
        const m = { page: n, type: t, x, y, w: 0, h: 0, color: t === 'highlight' ? this.opt.hcolor : this.opt.color, width: this.opt.width };
        if (t === 'redact') { m.type = 'cover'; m.fillColor = '#000000'; }
        if (t === 'draw') m.points = [[x, y]]; if (t === 'line' || t === 'arrow') { m.x2 = x; m.y2 = y; }
        this.drag = { m, x0: x, y0: y, ov, at };
        this.marks.push(m); this.drawMarks();
      });
      ov.addEventListener('pointermove', e => {
        const d = this.drag; if (!d || d.ov !== ov) return; const [x, y] = d.at(e);
        if (d.type === 'image') { d.w = Math.abs(x - d.x0); d.h = d.w * d.ratio; d.x = Math.min(x, d.x0); d.y = d.y0 + (y < d.y0 ? -d.h : 0); d.y = y < d.y0 ? d.y0 - d.h : d.y0; this.preview(ov, d); return; }
        const m = d.m;
        if (m.type === 'draw') m.points.push([x, y]); else if (m.type === 'line' || m.type === 'arrow') { m.x2 = x; m.y2 = y; } else { m.x = Math.min(x, d.x0); m.y = Math.min(y, d.y0); m.w = Math.abs(x - d.x0); m.h = Math.abs(y - d.y0); }
        this.drawMarks();
      });
      const end = e => {
        const d = this.drag; if (!d || d.ov !== ov) return; this.drag = null;
        if (d.type === 'image') { let { w: dw, h: dh, x: dx, y: dy } = d; if (dw < 6) { dw = Math.min(160, w * .4); dh = dw * d.ratio; dx = d.x0; dy = d.y0; } this.marks.push({ page: n, type: 'image', x: dx, y: dy, w: dw, h: dh, iw: this.img.iw, ih: this.img.ih, rgb: this.img.rgb, alpha: this.img.alpha, url: this.img.url }); this.drawMarks(); this.setTool('sel'); return; }
        const m = d.m, tiny = m.type === 'draw' ? m.points.length < 2 : (m.type === 'line' || m.type === 'arrow') ? Math.hypot(m.x2 - m.x, m.y2 - m.y) < 3 : (m.w < 3 || m.h < 3);
        if (tiny) this.marks.splice(this.marks.indexOf(m), 1); this.drawMarks();
      };
      ov.addEventListener('pointerup', end); ov.addEventListener('pointercancel', end);
    }
    preview(ov, d) { ov.querySelectorAll('.pv').forEach(x => x.remove()); ov.appendChild(sv('rect', { class: 'pv', x: d.x, y: d.y, width: d.w, height: d.h, fill: 'none', stroke: '#2f7fe0', 'stroke-dasharray': '4 3' })); }
    textAt(p, n, x, y) {
      p.querySelectorAll('.ted').forEach(x => x.remove());
      const ed = el('div', 'ted'); ed.contentEditable = 'plaintext-only'; if (ed.contentEditable !== 'plaintext-only') ed.contentEditable = 'true';
      const sz = this.opt.size; ed.style.left = x * this.scale + 'px'; ed.style.top = y * this.scale + 'px'; ed.style.fontSize = sz * this.scale + 'px'; ed.style.color = this.opt.color; ed.setAttribute('aria-label', 'Type the text');
      p.appendChild(ed); const born = Date.now(); setTimeout(() => ed.focus(), 30);
      let done = false; const fin = ok => { if (done) return; done = true; const t = ed.innerText.replace(/\n+$/, ''); ed.remove(); if (ok && t.trim()) { this.marks.push({ page: n, type: 'text', x, y, size: sz, color: this.opt.color, text: t }); this.drawMarks(); } };
      ed.onblur = () => { if (Date.now() - born < 700) { setTimeout(() => ed.focus(), 0); return; } fin(true); }; ed.onkeydown = e => { e.stopPropagation(); if (e.key === 'Escape') { e.preventDefault(); fin(false); } else if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); fin(true); } };
    }
    drawMarks() {
      this.main.querySelectorAll('svg.ov').forEach(o => o.querySelectorAll('[data-m],.pv').forEach(x => x.remove()));
      this.marks.forEach((m, i) => {
        const pg = this.main.querySelector(`.pd-pg[data-n="${m.page}"] svg.ov`); if (!pg) return; let g;
        const sel = i === this.msel, c = m.color || '#000';
        if (m.type === 'text') { g = sv('text', { x: m.x, y: m.y + m.size * .85, 'font-size': m.size, fill: c, 'font-family': 'Helvetica, Arial, sans-serif' }); m.text.split('\n').forEach((ln, k) => { const t = sv('tspan', { x: m.x, dy: k ? m.size * 1.2 : 0 }); t.textContent = ln; g.appendChild(t); }); }
        else if (m.type === 'highlight') g = sv('rect', { x: m.x, y: m.y, width: m.w, height: m.h, fill: c, opacity: .4 });
        else if (m.type === 'rect') g = sv('rect', { x: m.x, y: m.y, width: m.w, height: m.h, fill: 'none', stroke: c, 'stroke-width': m.width });
        else if (m.type === 'cover') g = sv('rect', { x: m.x, y: m.y, width: m.w, height: m.h, fill: m.fillColor || '#fff', stroke: m.fillColor ? 'none' : '#bbb' });
        else if (m.type === 'ellipse') g = sv('ellipse', { cx: m.x + m.w / 2, cy: m.y + m.h / 2, rx: m.w / 2, ry: m.h / 2, fill: 'none', stroke: c, 'stroke-width': m.width });
        else if (m.type === 'draw') g = sv('polyline', { points: m.points.map(p => p.join(',')).join(' '), fill: 'none', stroke: c, 'stroke-width': m.width, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' });
        else if (m.type === 'line' || m.type === 'arrow') {
          g = sv('g', {}); g.appendChild(sv('line', { x1: m.x, y1: m.y, x2: m.x2, y2: m.y2, stroke: c, 'stroke-width': m.width, 'stroke-linecap': 'round' }));
          if (m.type === 'arrow') { const a = Math.atan2(m.y2 - m.y, m.x2 - m.x), hl = 8 + m.width * 2; for (const da of [.5, -.5]) g.appendChild(sv('line', { x1: m.x2, y1: m.y2, x2: m.x2 - hl * Math.cos(a + da), y2: m.y2 - hl * Math.sin(a + da), stroke: c, 'stroke-width': m.width, 'stroke-linecap': 'round' })); }
        } else if (m.type === 'image') g = sv('image', { x: m.x, y: m.y, width: m.w, height: m.h, href: m.url, preserveAspectRatio: 'none' });
        if (!g) return; g.setAttribute('data-m', i); if (sel) { g.classList.add('selm'); g.setAttribute('stroke-dasharray', m.type === 'image' ? '' : g.getAttribute('stroke-dasharray') || ''); }
        if (sel) { const b = g.getBBox ? null : null; } pg.appendChild(g);
        if (sel) { requestAnimationFrame(() => { try { const bb = g.getBBox(); pg.appendChild(sv('rect', { class: 'pv', x: bb.x - 3, y: bb.y - 3, width: bb.width + 6, height: bb.height + 6, fill: 'none', stroke: '#2f7fe0', 'stroke-dasharray': '4 3', 'pointer-events': 'none' })); } catch (_) { } }); }
      });
      this.foot();
    }
    async pickImage() {
      const p = await pickFile(null, 'Choose a picture or signature (PNG with a clear background works best)'); if (!p || !/\.(png|jpe?g|gif|webp|bmp)$/i.test(p)) { if (p) toast('Choose a PNG, JPG, GIF, WEBP or BMP picture.', 'err'); this.setTool(null); return; }
      const url = `/media?t=${encodeURIComponent(TOKEN)}&path=${encodeURIComponent(p)}`;
      try { this.img = await this.readImage(p); toast('Click on the page where it goes, or drag to choose its size.', 'info', 3500); } catch (e) { toast('That picture could not be read.', 'err'); this.setTool(null); }
    }
    async flush() {
      if (!this.marks.length) return true;
      const items = this.marks.map(m => { const o = { ...m }; delete o.url; if (o.type === 'text') o.text = m.text; return o; });
      try { await this.send({ op: 'annotate', items }); this.marks = []; this.msel = -1; await this.reload(); return true; } catch (e) { fail(e); return false; }
    }

    // ---- actions
    async send(p) { const r = await api('pdf/op', { id: this.id, ...p }); this.s = r; this.ver = r.version; return r; }
    async op(p) {
      if (!await this.flush()) return null;
      try { const r = await this.send(p); await this.reload(); return r; } catch (e) { fail(e); return null; }
    }
    targets() { return [...(this.sel.size ? this.sel : new Set([this.cur]))].sort((a, b) => a - b); }
    spec(list) { const out = []; let a = null, b = null; for (const n of [...list, 1e9]) { if (a === null) { a = b = n; } else if (n === b + 1) b = n; else { out.push(a === b ? '' + a : `${a}-${b}`); a = b = n; } } return out.join(', '); }
    async act(k) {
      const T = this.targets();
      if (k === 'save') return this.save();
      if (k === 'undo') { if (this.marks.length) { this.marks.pop(); this.drawMarks(); return; } if (!this.s.undo) return; try { this.s = await api('pdf/undo', { id: this.id }); this.ver = this.s.version; await this.reload(); } catch (e) { fail(e); } return; }
      if (k === 'rotl' || k === 'rotr') return this.op({ op: 'rotate', pages: T, deg: k === 'rotl' ? -90 : 90 });
      if (k === 'del') { if (T.length >= this.s.pages) { toast('A PDF needs at least one page.', 'err'); return; } if (T.length > 1 && !await modal('Delete pages', `<p>Delete ${T.length} pages (${esc(this.spec(T))})? You can undo this.</p>`, [{ label: 'Cancel', value: false }, { label: 'Delete', primary: true, value: true }], { cls: 'compact', sev: 'warn', label: 'Please confirm' })) return; return this.op({ op: 'delete', pages: T }); }
      if (k === 'blank') { const r = await this.op({ op: 'blank', after: this.cur }); if (r) this.goto(this.cur + 1); return; }
      if (k === 'merge') return this.dlgMerge();
      if (k === 'extract') return this.dlgExtract(T);
      if (k === 'split') return this.dlgSplit();
      if (k === 'crop') return this.dlgCrop(T);
      if (k === 'pics') return this.dlgPics();
      if (k === 'topics') return this.exportImages(T);
      if (k === 'txt') return this.saveText();
      if (k === 'wm') return this.dlgWatermark(T);
      if (k === 'nums') return this.dlgNumbers();
      if (k === 'info') return this.dlgInfo();
      if (k === 'zip') { const before = this.s.bytes; const r = await this.op({ op: 'compress' }); if (r) toast(r.bytes < before ? `Smaller: ${human(before)} to ${human(r.bytes)}` : `Already compact (${human(r.bytes)}).`, 'ok'); return; }
      if (k === 'pw') return this.dlgPassword();
      if (k === 'copy') return this.copyText();
      if (k === 'redact') return this.redact();
      if (k === 'compare') return this.compare();
      if (k === 'fp') return this.find(this.root.querySelector('.pd-q').value, -1);
      if (k === 'fn') return this.find(this.root.querySelector('.pd-q').value, 1);
      if (k === 'zin') return this.zoom(1.2); if (k === 'zout') return this.zoom(1 / 1.2); if (k === 'zfit') { this.fit = true; this.fitWidth(); this.root.querySelector('.zv').textContent = Math.round(this.scale * 100) + '%'; }
    }
    onKey(e) {
      if (e.target.closest('input,select,textarea,.ted')) return;
      if ((e.key === 'Delete' || e.key === 'Backspace') && this.msel >= 0) { e.preventDefault(); this.marks.splice(this.msel, 1); this.msel = -1; this.drawMarks(); return; }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') { e.preventDefault(); e.stopPropagation(); this.act('undo'); return; }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') { e.preventDefault(); e.stopPropagation(); this.save(); return; }
      if ((e.ctrlKey || e.metaKey) && (e.key === '+' || e.key === '=')) { e.preventDefault(); this.zoom(1.2); return; }
      if ((e.ctrlKey || e.metaKey) && e.key === '-') { e.preventDefault(); this.zoom(1 / 1.2); return; }
      if (e.key === 'Escape' && this.tool) { this.setTool(null); }
    }
    async save() {
      if (!await this.flush()) return;
      try {
        let to = ''; if (this.vaultData) { to = await saveDialog(this.name.replace(/\.pdf$/i, '') + ' (edited).pdf', prefs.get('dir', ''), 'Save a copy'); if (!to) return; }
        const r = await api('pdf/save', to ? { id: this.id, path: to } : { id: this.id }); this.savedVer = this.ver; this.savedProt = true;
        toast(`Saved a new file: ${baseName(r.path)}`, 'ok', 6000); this.savedPath = r.path;
        const bt = $('#toasts .toast:last-child'); void bt;
        if (!this.s.protect) { if (await modal('Saved', `<p>${esc(r.path)}</p>`, [{ label: 'Close', value: false }, { label: 'Open it', primary: true, value: true }], { cls: 'compact', sev: 'info', label: 'Saved' })) actions.openPath(r.path); }
      } catch (e) { fail(e); }
    }
    dlg(title, body, okLabel, getter) {
      return modal(title, `<div class="pd-dlg"><div class="body">${body}</div></div>`, [{ label: 'Cancel', value: null }, { label: okLabel, primary: true, value: m => getter(m) }], { cls: 'pd-dlg' });
    }
    async dlgExtract(T) {
      const v = await this.dlg('Extract pages', `<p>Saves the chosen pages as a new PDF next to this file.</p><label>Pages<input type="text" class="rg" value="${esc(this.spec(T))}" spellcheck="false" placeholder="1-3, 5"></label>`, 'Extract', m => m.querySelector('.rg').value);
      if (!v) return; try { const r = await api('pdf/export', { id: this.id, mode: 'extract', ranges: v }); toast(`Saved ${baseName(r.files[0])}`, 'ok'); actions.openPath(r.files[0]); } catch (e) { fail(e); }
    }
    async dlgSplit() {
      const v = await this.dlg('Split into several files', `<p>${this.s.pages} pages. The parts are saved next to this file.</p><label class="r"><input type="radio" name="sm" value="every" checked> Every <input type="number" class="ev" min="1" max="${this.s.pages}" value="1" style="width:80px"> page(s) in one file</label><label class="r"><input type="radio" name="sm" value="ranges"> Ranges<input type="text" class="rg" placeholder="1-3; 4-6; 7-" spellcheck="false"></label>`, 'Split', m => ({ mode: m.querySelector('[name=sm]:checked').value, every: +m.querySelector('.ev').value, ranges: m.querySelector('.rg').value }));
      if (!v) return; try { const r = v.mode === 'every' ? await api('pdf/export', { id: this.id, mode: 'split', every: v.every }) : await api('pdf/export', { id: this.id, mode: 'split', ranges: v.ranges }); toast(`Saved ${r.files.length} files next to this one.`, 'ok'); actions.openPath(r.files[0]); } catch (e) { fail(e); }
    }
    /** a dialog with a list of files the person adds one by one (PDF files to merge, pictures to add) */
    async fileDialog({ title, intro, pick, re, ok, extra, get }) {
      const files = []; const render = m => { m.querySelector('.fls').innerHTML = files.map((f, i) => `<div class="fl"><span title="${esc(f)}">${esc(baseName(f))}</span><button class="flat rm" data-i="${i}" aria-label="Remove">${ic('x', 12)}</button></div>`).join('') || '<p>No files yet.</p>'; m.querySelectorAll('.rm').forEach(b => b.onclick = () => { files.splice(+b.dataset.i, 1); render(m); }); };
      const p = modal(title, `<div class="pd-dlg"><div class="body"><p>${intro}</p><div class="fls" style="display:flex;flex-direction:column;gap:6px"></div><div><button class="add">${ic('plus', 14)} Add a file…</button></div>${extra}</div></div>`,
        [{ label: 'Cancel', value: null }, { label: ok, primary: true, value: m => get(m) }], { cls: 'pd-dlg' });
      const m = [...document.querySelectorAll('#modals .modal.pd-dlg')].pop(); if (m) { render(m); m.querySelector('.add').onclick = async () => { const f = await pickFile(null, pick); if (f && re.test(f)) { files.push(f); render(m); } else if (f) toast('That is not the kind of file this needs.', 'err'); }; }
      const v = await p; if (!v) return null; if (!files.length) { toast('Add at least one file first.', 'err'); return null; } return { files, v };
    }
    async dlgMerge() {
      const r = await this.fileDialog({ title: 'Merge PDF files', intro: `Pages of the files below are added to ${esc(this.name)}.`, pick: 'Add a PDF file', re: /\.pdf$/i, ok: 'Merge', extra: '<label>Put them<select class="wh"><option value="end">after this file</option><option value="start">before this file</option></select></label>', get: m => ({ where: m.querySelector('.wh').value }) });
      if (r) return this.op({ op: 'merge', paths: r.files, where: r.v.where });
    }
    async readImage(path, ak = 1) {
      const url = `/media?t=${encodeURIComponent(TOKEN)}&path=${encodeURIComponent(path)}`, im = new Image(); im.src = url; await im.decode();
      let { naturalWidth: w, naturalHeight: h } = im; const k = Math.min(1, 1600 / Math.max(w, h)); w = Math.max(1, Math.round(w * k)); h = Math.max(1, Math.round(h * k));
      const c = document.createElement('canvas'); c.width = w; c.height = h; const x = c.getContext('2d'); x.drawImage(im, 0, 0, w, h); const d = x.getImageData(0, 0, w, h).data;
      const rgb = new Uint8Array(w * h * 3), al = new Uint8Array(w * h); for (let i = 0, j = 0, q = 0; i < d.length; i += 4, q++) { rgb[j++] = d[i]; rgb[j++] = d[i + 1]; rgb[j++] = d[i + 2]; al[q] = Math.round(d[i + 3] * ak); }
      const b64 = u8 => { let s = ''; for (let i = 0; i < u8.length; i += 0x8000) s += String.fromCharCode.apply(null, u8.subarray(i, i + 0x8000)); return btoa(s); };
      return { rgb: b64(rgb), alpha: b64(al), iw: w, ih: h, url: c.toDataURL('image/png') };
    }
    async dlgPics() {
      const r = await this.fileDialog({ title: 'Add pictures as pages', intro: 'Each picture becomes a page.', pick: 'Add a picture', re: /\.(png|jpe?g|gif|webp|bmp)$/i, ok: 'Add pages', extra: '<label>Put them<select class="wh"><option value="end">after the last page</option><option value="start">before the first page</option></select></label>', get: m => ({ where: m.querySelector('.wh').value }) });
      if (!r) return; const items = []; try { for (const f of r.files) { const im = await this.readImage(f); items.push({ rgb: im.rgb, alpha: im.alpha, iw: im.iw, ih: im.ih }); } } catch (_) { toast('A picture could not be read.', 'err'); return; }
      return this.op({ op: 'imgpages', items, where: r.v.where });
    }
    async exportImages(T) {
      if (!await this.flush()) return; toast(`Drawing ${T.length} page${T.length === 1 ? '' : 's'}…`, 'info', 1500); const files = [];
      try {
        for (const n of T) {
          const page = await this.doc.getPage(n), vp = page.getViewport({ scale: 2 }), c = document.createElement('canvas'); c.width = Math.round(vp.width); c.height = Math.round(vp.height);
          const x = c.getContext('2d'); x.fillStyle = '#fff'; x.fillRect(0, 0, c.width, c.height); await page.render({ canvasContext: x, viewport: vp }).promise;
          const data = c.toDataURL('image/png').split(',')[1]; const r = await api('pdf/saveimages', { id: this.id, images: [{ page: n, data }] }); files.push(...r.files);
        }
        toast(`Saved ${files.length} picture${files.length === 1 ? '' : 's'} next to this file (${baseName(files[0])}${files.length > 1 ? ', …' : ''})`, 'ok', 6000);
      } catch (e) { fail(e); }
    }
    async redact() {
      const black = [...new Set(this.marks.filter(m => m.type === 'cover' && m.fillColor === '#000000').map(m => m.page))].sort((a, b) => a - b);
      if (!black.length) { toast('Draw black boxes first with the Redact box tool in Mark up, then press this button again.', 'info', 6000); this.setTool('redact'); return; }
      const ok = await modal('Remove the covered text for good', `<div class="pd-dlg"><div class="body"><p>Page${black.length === 1 ? '' : 's'} ${esc(this.spec(black))} will be turned into pictures with the black boxes burnt in, so the text under the boxes is really gone. Those pages can then no longer be searched or selected. You can undo this until you save.</p></div></div>`, [{ label: 'Cancel', value: false }, { label: 'Redact', primary: true, value: true }], { cls: 'pd-dlg' });
      if (!ok) return; if (!await this.flush()) return;
      toast('Working…', 'info', 1500); const items = [];
      try {
        for (const n of black) {
          const page = await this.doc.getPage(n), vp = page.getViewport({ scale: 1.5 }), c = document.createElement('canvas'); c.width = Math.round(vp.width); c.height = Math.round(vp.height);
          const x = c.getContext('2d'); x.fillStyle = '#fff'; x.fillRect(0, 0, c.width, c.height); await page.render({ canvasContext: x, viewport: vp }).promise;
          const d = x.getImageData(0, 0, c.width, c.height).data, rgb = new Uint8Array(c.width * c.height * 3); for (let i = 0, j = 0; i < d.length; i += 4) { rgb[j++] = d[i]; rgb[j++] = d[i + 1]; rgb[j++] = d[i + 2]; }
          items.push({ page: n, iw: c.width, ih: c.height, rgb: u8b64(rgb) });
        }
      } catch (e) { fail(e); return; }
      const r = await this.op({ op: 'flatten', items }); if (r) toast(`Redacted page${black.length === 1 ? '' : 's'} ${this.spec(black)}`, 'ok');
    }
    async compare() {
      if (!await this.flush()) return;
      const other = await pickFile(null, 'Compare this PDF with…'); if (!other) return;
      toast('Reading both files…', 'info', 2000); let oid = null;
      try {
        const mine = []; for (let i = 1; i <= this.s.pages; i++) mine.push(await this.pageText(i));
        const a = await api('pdf/savetext', { id: this.id, text: mine.join('\n\n') });
        let o; try { o = await api('pdf/open', { path: other }); } catch (e) { toast(e.message === 'password' ? 'That PDF has a password: open it first, then compare.' : e.message, 'err', 5000); return; }
        oid = o.id; const L = await lib();
        const buf = await (await fetch(`/pdf/bytes?t=${encodeURIComponent(TOKEN)}&id=${oid}&v=${o.version}`)).arrayBuffer();
        const od = await L.getDocument({ data: buf, isEvalSupported: false, useSystemFonts: false }).promise, tx = [];
        for (let i = 1; i <= od.numPages; i++) { const tc = await (await od.getPage(i)).getTextContent(); tx.push(tc.items.map(x => x.str + (x.hasEOL ? '\n' : '')).join('')); }
        try { od.destroy(); } catch (_) { }
        const b = await api('pdf/savetext', { id: oid, text: tx.join('\n\n') });
        toast(`The text of both files was saved as ${baseName(a.path)} and ${baseName(b.path)}.`, 'ok', 5000);
        await actions.newDiff({ path: a.path }, { path: b.path });
      } catch (e) { fail(e); } finally { if (oid) api('pdf/close', { id: oid }).catch(() => { }); }
    }
    async saveText() {
      if (!await this.flush()) return; const out = []; for (let i = 1; i <= this.s.pages; i++) out.push(await this.pageText(i));
      try { const r = await api('pdf/savetext', { id: this.id, text: out.join('\n\n') }); toast(`Saved ${baseName(r.path)}`, 'ok'); actions.openPath(r.path); } catch (e) { fail(e); }
    }
    async dlgCrop(T) {
      const v = await this.dlg('Crop pages', `<p>Trim this much from each edge. Nothing is deleted.</p><div class="row2"><label>Top (mm)<input type="number" class="ct" value="10" min="0"></label><label>Bottom (mm)<input type="number" class="cb" value="10" min="0"></label></div><div class="row2"><label>Left (mm)<input type="number" class="cl" value="10" min="0"></label><label>Right (mm)<input type="number" class="cr" value="10" min="0"></label></div><label>Pages<select class="pg"><option value="all">All pages</option>${T.length < this.s.pages ? `<option value="sel"${T.length ? ' selected' : ''}>Selected pages (${esc(this.spec(T))})</option>` : ''}</select></label>`, 'Crop', m => { const k = 72 / 25.4; return { top: +m.querySelector('.ct').value * k, bottom: +m.querySelector('.cb').value * k, left: +m.querySelector('.cl').value * k, right: +m.querySelector('.cr').value * k, pages: m.querySelector('.pg').value === 'sel' ? T : [] }; });
      if (v) await this.op({ op: 'crop', ...v });
    }
    async dlgWatermark(T) {
      const sw = e => { const m = e.target.closest && e.target.closest('.pd-dlg'); if (!m || !e.target.classList.contains('kind')) return; const pic = e.target.value === 'pic'; m.querySelector('.wm-t').hidden = pic; m.querySelector('.wm-p').hidden = !pic; };
      document.addEventListener('change', sw);
      try {
      const v = await this.dlg('Watermark', `<label>Use<select class="kind"><option value="text">A text</option><option value="pic">A picture</option></select></label><div class="wm-t"><label>Text<input type="text" class="tx" value="DRAFT" spellcheck="false"></label><div class="row2"><label>Size<input type="number" class="sz" value="72" min="8" max="300"></label><label>Angle<input type="number" class="an" value="45" min="-90" max="90"></label></div><div class="row2"><label>Strength (1 to 100)<input type="number" class="op" value="18" min="3" max="100"></label><label>Colour<input type="color" class="co" value="#808080" style="height:var(--h);width:100%"></label></div></div><div class="wm-p" hidden><p>You choose the picture after pressing the button. It is put in the middle of the pages. Use "Strength" for how see-through it is.</p><label>Size (percent of the page width)<input type="number" class="pz" value="50" min="5" max="100"></label></div><label>Pages<select class="pg"><option value="all">All pages</option>${T.length < this.s.pages ? `<option value="sel">Selected pages (${esc(this.spec(T))})</option>` : ''}</select></label>`, 'Add watermark', m => ({ text: m.querySelector('.tx').value, size: +m.querySelector('.sz').value, angle: +m.querySelector('.an').value, opacity: +m.querySelector('.op').value / 100, color: m.querySelector('.co').value, pages: m.querySelector('.pg').value === 'sel' ? T : [], kind: m.querySelector('.kind').value, frac: +m.querySelector('.pz').value / 100 }));
      if (!v) return;
      if (v.kind === 'pic') {
        const f = await pickFile(null, 'Choose the picture for the watermark'); if (!f) return;
        let im; try { im = await this.readImage(f, Math.min(1, Math.max(.03, v.opacity))); } catch (_) { toast('The picture could not be read.', 'err'); return; }
        return this.op({ op: 'annotate', items: [{ allPages: true, pages: v.pages, type: 'image', frac: v.frac, iw: im.iw, ih: im.ih, rgb: im.rgb, alpha: im.alpha }] });
      }
      await this.op({ op: 'watermark', ...v });
      } finally { document.removeEventListener('change', sw); }
    }
    async dlgNumbers() {
      const v = await this.dlg('Page numbers', `<div class="row2"><label>Position<select class="ps"><option value="bc">Bottom, centre</option><option value="br">Bottom, right</option><option value="bl">Bottom, left</option><option value="tc">Top, centre</option><option value="tr">Top, right</option><option value="tl">Top, left</option></select></label><label>Looks like<select class="fm"><option value="{n}">3</option><option value="Page {n}">Page 3</option><option value="{n} / {total}">3 / 12</option><option value="Page {n} of {total}">Page 3 of 12</option></select></label></div><div class="row2"><label>First number<input type="number" class="st" value="1"></label><label>Size<input type="number" class="sz" value="11" min="6" max="48"></label></div>`, 'Add numbers', m => ({ pos: m.querySelector('.ps').value, format: m.querySelector('.fm').value, start: +m.querySelector('.st').value, size: +m.querySelector('.sz').value }));
      if (v) await this.op({ op: 'numbers', ...v });
    }
    async dlgInfo() {
      const m0 = this.s.meta || {}, sz = this.s.sizes[0] || [0, 0];
      const v = await this.dlg('PDF details', `<p>${this.s.pages} pages · ${paper(sz[0], sz[1])} · ${human(this.s.bytes)}</p><label>Title<input type="text" class="ti" value="${esc(m0.title || '')}"></label><label>Author<input type="text" class="au" value="${esc(m0.author || '')}"></label><label>Subject<input type="text" class="su" value="${esc(m0.subject || '')}"></label><label>Keywords<input type="text" class="ke" value="${esc(m0.keywords || '')}"></label><label class="r"><input type="checkbox" class="cl"> Remove all of these details (title, author, dates, program names)</label>`, 'Apply', m => ({ clear: m.querySelector('.cl').checked, title: m.querySelector('.ti').value, author: m.querySelector('.au').value, subject: m.querySelector('.su').value, keywords: m.querySelector('.ke').value }));
      if (!v) return; if (v.clear) await this.op({ op: 'meta_clear' }); else await this.op({ op: 'meta', title: v.title, author: v.author, subject: v.subject, keywords: v.keywords });
    }
    async dlgPassword() {
      const v = await this.dlg('Password', `<p>${this.s.protect ? 'A password is set for the next save.' : 'Set when you save. Leave empty for none.'}</p><label>Password to open the file<input type="password" class="pw" autocomplete="new-password" value=""></label>`, 'Set', m => m.querySelector('.pw').value);
      if (v === null) return; try { this.s = await api('pdf/op', { id: this.id, op: 'protect', user: v }); this.savedProt = false; this.foot(); toast(v ? 'The password will be set when you save.' : 'Saves will have no password.', 'ok'); } catch (e) { fail(e); }
    }
    async pageText(n) { if (this.texts[n] === undefined) { const pg = await this.doc.getPage(n), tc = await pg.getTextContent(); this.texts[n] = tc.items.map(i => i.str + (i.hasEOL ? '\n' : '')).join(' '); } return this.texts[n]; }
    async copyText() {
      toast('Reading the text…', 'info', 1500); let out = [];
      for (let i = 1; i <= this.s.pages; i++) out.push(await this.pageText(i));
      const t = out.join('\n\n'); if (!t.trim()) { toast('This PDF has no text to copy (it may be a scan).', 'err'); return; }
      try { await navigator.clipboard.writeText(t); toast(`Copied ${t.length.toLocaleString()} characters`, 'ok'); } catch (_) { toast('The browser did not allow copying.', 'err'); }
    }
    mark(p) { const q = this.hits; p.querySelectorAll('.textLayer span').forEach(s => s.classList.toggle('hit', !!q && s.textContent.toLowerCase().includes(q))); }
    async find(term, dir) {
      const q = term.trim().toLowerCase(); this.hits = q; this.main.querySelectorAll('.pd-pg').forEach(p => this.mark(p));
      if (!q) { this.hitPages = []; return; }
      const found = []; for (let i = 1; i <= this.s.pages; i++) if ((await this.pageText(i)).toLowerCase().includes(q)) found.push(i);
      this.hitPages = found; if (!found.length) { this.root.querySelector('.wait').textContent = 'No matches'; return; }
      this.root.querySelector('.wait').textContent = `${found.length} page${found.length === 1 ? '' : 's'} with a match`;
      let n; if (dir === 0) n = found.find(x => x >= this.cur) || found[0]; else if (dir > 0) n = found.find(x => x > this.cur) || found[0]; else n = [...found].reverse().find(x => x < this.cur) || found[found.length - 1];
      this.goto(n);
    }
  }
  window.PdfTab = PdfTab;
})();
