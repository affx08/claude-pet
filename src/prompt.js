// The prompt card: Claude's questions, permission requests and plans, answered with a click.
const $ = (s) => document.querySelector(s);
const body = $('#body'), actions = $('#actions');
let cur = null, keys = {};

function h(tag, props = {}, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'cls') el.className = v;
    else if (v !== false && v != null) el.setAttribute(k, v === true ? '' : v);
  }
  for (const c of kids.flat()) if (c != null && c !== false) el.append(c.nodeType ? c : document.createTextNode(String(c)));
  return el;
}
const btn = (label, onclick, cls = '', key) => {
  if (key) keys[key] = onclick;
  return h('button', { cls: 'btn ' + cls, onclick }, key ? h('kbd', {}, key) : null, h('span', {}, label));
};
const send = (r) => { if (!cur) return; api.call('card_answer', { r: { id: cur.id, ...r } }); cur = null; };
const terminal = () => send({ action: 'terminal' });
const grow = (t) => { t.style.height = 'auto'; t.style.height = Math.min(t.scrollHeight, 120) + 'px'; };
const onEnter = (t, fn) => t.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); fn(); } });

function render(p) {
  cur = p; keys = {};
  body.replaceChildren(); actions.replaceChildren();
  if (!p) return;
  $('#meta').replaceChildren(...(p.project ? [h('span', { cls: 'dot', style: `background:${projectColor(p.project)}` }), p.project] : []));
  // one tab per waiting question, so projects can be answered in any order
  const tabs = p.tabs || [];
  $('#tabs').replaceChildren(...(tabs.length > 1 ? tabs.map((t) => h('button', {
    cls: 'tab' + (t.id === p.id ? ' on' : ''), 'aria-pressed': t.id === p.id,
    onclick: () => t.id !== p.id && api.call('select_prompt', { id: t.id }),
  }, h('span', { cls: 'dot', style: `background:${projectColor(t.project)}` }), t.project || t.tool || 'Claude')) : []));
  ({ question, plan, permission })[p.kind](p, p.input || {});
  actions.append(h('button', { cls: 'link', onclick: terminal }, h('kbd', {}, 'esc'), 'answer in terminal'));
  const first = body.querySelector('.opt, textarea') || actions.querySelector('.btn');
  if (first) first.focus({ preventScroll: true });
}

// ---------- AskUserQuestion: a ❯ picker per question, plus "Type something" ----------
function question(p, input) {
  $('#title').textContent = 'Claude has a question';
  const qs = Array.isArray(input.questions) ? input.questions : [];
  const picked = qs.map(() => new Set()), other = qs.map(() => '');
  const single = qs.length === 1 && !qs[0].multiSelect;
  const submit = btn('Send answer', () => {
    const answers = {};
    qs.forEach((q, i) => {
      const parts = [...picked[i]];
      if (other[i].trim()) parts.push(other[i].trim());
      answers[q.question] = parts.join(', ');
    });
    send({ action: 'answers', answers });
  }, 'primary', '⏎');
  delete keys['⏎'];
  const ready = () => { submit.disabled = !qs.every((_, i) => picked[i].size || other[i].trim()); };

  qs.forEach((q, i) => {
    const multi = !!q.multiSelect, options = q.options || [];
    const field = h('textarea', { rows: 1, placeholder: multi ? 'Add something else' : 'Type something', 'aria-label': 'Your own answer' });
    const rows = options.map((o, j) => {
      const mark = h('span', { cls: 'num' }, multi ? '[ ]' : `${j + 1}.`);
      const el = h('button', { cls: 'opt', 'aria-pressed': 'false', onclick: () => choose() },
        h('span', { cls: 'ptr' }, '❯'), mark, h('span', { cls: 'l' }, o.label), o.description ? h('span', { cls: 'd' }, o.description) : null);
      const choose = () => {
        if (multi) picked[i].has(o.label) ? picked[i].delete(o.label) : picked[i].add(o.label);
        else { picked[i].clear(); picked[i].add(o.label); other[i] = ''; field.value = ''; grow(field); }
        rows.forEach((r) => sync(r));
        ready();
        if (single) submit.click(); // one question, one choice: answer right away
      };
      el.sync = () => {
        const on = picked[i].has(o.label);
        el.classList.toggle('on', on); el.setAttribute('aria-pressed', on);
        if (multi) mark.textContent = on ? '[x]' : '[ ]';
      };
      if (qs.length === 1 && j < 9) keys[String(j + 1)] = choose;
      return el;
    });
    const sync = (r) => r.sync();
    field.addEventListener('input', () => {
      other[i] = field.value; grow(field);
      if (!multi && field.value.trim()) { picked[i].clear(); rows.forEach(sync); }
      ready();
    });
    onEnter(field, () => { if (!submit.disabled) submit.click(); });
    const n = multi ? '[+]' : `${options.length + 1}.`;
    body.append(h('div', { cls: 'q' },
      q.header ? h('div', { cls: 'topic' }, q.header) : null,
      h('p', { cls: 'ask' }, q.question || ''),
      multi ? h('p', { cls: 'hint' }, 'Pick any that apply') : null,
      rows,
      h('label', { cls: 'other' }, h('span', { cls: 'ptr' }, '❯'), h('span', { cls: 'num' }, n), field)));
  });
  ready();
  if (!single) actions.append(submit);
}

// ---------- ExitPlanMode ----------
function plan(p, input) {
  $('#title').textContent = 'Plan ready. Start coding?';
  const box = h('div', { cls: 'plan' });
  box.innerHTML = markdown(String(input.plan || 'No plan text.'));
  body.append(box);
  const fb = h('textarea', { rows: 2, placeholder: 'What should Claude change in the plan?', 'aria-label': 'Feedback' });
  const note = h('div', { cls: 'note hidden' }, fb);
  body.append(note);
  onEnter(fb, () => keep.click());
  const keep = btn('Keep planning', () => {
    if (note.classList.contains('hidden')) { note.classList.remove('hidden'); fb.focus(); return; }
    send({ action: 'deny', message: fb.value.trim() ? `Keep planning. Feedback: ${fb.value.trim()}` : 'Keep planning; the user did not approve this plan yet.' });
  }, '', '3');
  actions.append(btn('Yes, auto-accept edits', () => send({ action: 'acceptEdits' }), 'primary', '1'),
    btn('Yes, ask per edit', () => send({ action: 'allow' }), '', '2'), keep);
}

// ---------- any other permission ----------
function permission(p, input) {
  const tool = p.tool || 'a tool';
  const nice = { Bash: 'Run this command?', Write: 'Create this file?', Edit: 'Make this edit?', MultiEdit: 'Make these edits?',
    WebFetch: 'Open this page?', WebSearch: 'Search the web?', NotebookEdit: 'Edit this notebook?' }[tool];
  $('#title').textContent = nice || `Allow ${tool.startsWith('mcp__') ? tool.split('__').slice(1).join(' ') : tool}?`;
  const path = input.file_path || input.notebook_path;
  if (path) body.append(h('div', { cls: 'path' }, path));
  if (tool === 'Bash') {
    body.append(h('pre', {}, h('span', { cls: 'ps' }, '$ '), input.command || ''));
    if (input.description) body.append(h('p', { cls: 'muted' }, input.description));
  } else if (tool === 'Edit' || tool === 'MultiEdit') {
    const edits = input.edits || [{ old_string: input.old_string, new_string: input.new_string }];
    const pre = h('pre', {});
    edits.slice(0, 4).forEach((e) => {
      clip(e.old_string).forEach((l) => pre.append(h('span', { cls: 'del' }, '- ' + l)));
      clip(e.new_string).forEach((l) => pre.append(h('span', { cls: 'add' }, '+ ' + l)));
    });
    body.append(pre);
  } else if (tool === 'Write') {
    body.append(h('pre', {}, clip(input.content, 14).join('\n')));
  } else if (input.url || input.query) {
    body.append(h('pre', {}, input.url || input.query));
    if (input.prompt) body.append(h('p', { cls: 'muted' }, input.prompt));
  } else {
    body.append(h('pre', {}, JSON.stringify(input, null, 2).slice(0, 1500)));
  }
  const why = h('textarea', { rows: 1, placeholder: 'Tell Claude what to do instead (optional)', 'aria-label': 'Reason' });
  const note = h('div', { cls: 'note hidden' }, why);
  body.append(note);
  why.addEventListener('input', () => grow(why));
  onEnter(why, () => deny.click());
  const deny = btn('No', () => {
    if (note.classList.contains('hidden')) { note.classList.remove('hidden'); why.focus(); deny.lastChild.textContent = 'Send no'; return; }
    send({ action: 'deny', message: why.value.trim() || undefined });
  }, 'bad', p.canAlways ? '3' : '2');
  actions.append(btn('Yes', () => send({ action: 'allow' }), 'primary', '1'));
  if (p.canAlways) actions.append(btn("Yes, don't ask again", () => send({ action: 'allowAlways' }), '', '2'));
  actions.append(deny);
}

function clip(s, n = 8) {
  const lines = String(s ?? '').split('\n');
  return lines.length > n ? [...lines.slice(0, n), `… ${lines.length - n} more lines`] : lines;
}

// tiny, escaped markdown: headings, lists, bold, inline + fenced code
function markdown(src) {
  const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
  const inline = (s) => esc(s).replace(/`([^`]+)`/g, '<code>$1</code>').replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>');
  let out = '', list = null, fence = null;
  const close = () => { if (list) { out += `</${list}>`; list = null; } };
  for (const line of src.split('\n')) {
    if (line.startsWith('```')) { if (fence !== null) { out += `<pre>${esc(fence)}</pre>`; fence = null; } else { close(); fence = ''; } continue; }
    if (fence !== null) { fence += line + '\n'; continue; }
    let m;
    if ((m = line.match(/^(#{1,3})\s+(.*)/))) { close(); out += `<h${m[1].length}>${inline(m[2])}</h${m[1].length}>`; }
    else if ((m = line.match(/^\s*[-*]\s+(.*)/)) || (m = line.match(/^\s*\d+[.)]\s+(.*)/))) {
      const t = /^\s*\d/.test(line) ? 'ol' : 'ul';
      if (list !== t) { close(); out += `<${t}>`; list = t; }
      out += `<li>${inline(m[1])}</li>`;
    } else if (line.trim()) { close(); out += `<p>${inline(line)}</p>`; }
    else close();
  }
  close();
  if (fence !== null) out += `<pre>${esc(fence)}</pre>`;
  return out;
}

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') return terminal();
  if (e.target.matches('textarea, input')) return;
  if (keys[e.key]) { e.preventDefault(); keys[e.key](); }
});

new ResizeObserver(() => api.call('card_size', { h: $('#wrap').offsetHeight })).observe($('#wrap'));
api.on('prompt', render);
api.call('current_prompt').then(render);
