// Each project gets a stable color, so the bubble, the card and the project list agree on whose it is.
window.projectColor = (name) => {
  const colors = ['#6A9BCC', '#7FB77E', '#D4A843', '#B98AD0', '#5FB3B3', '#E58FA5', '#C8875B'];
  let h = 0;
  for (const c of String(name || '')) h = (h * 31 + c.codePointAt(0)) >>> 0;
  return colors[h % colors.length];
};

// Thin bridge to the Rust side. Outside Tauri (opening the HTML in a browser) it becomes a no-op
// with a demo mode, so the look can be tweaked without building the app.
(function () {
  const T = window.__TAURI__;
  if (T) {
    window.api = {
      on: (ch, fn) => T.event.listen(ch, (e) => fn(e.payload)),
      call: (cmd, args) => T.core.invoke(cmd, args),
    };
    return;
  }
  const handlers = {};
  let pos = { x: 300, y: 500 };
  window.api = {
    demo: true,
    on: (ch, fn) => { (handlers[ch] = handlers[ch] || []).push(fn); },
    emit: (ch, d) => (handlers[ch] || []).forEach((f) => f(d)),
    call: async (cmd, a) => {
      // docs/media/stage.html hosts this page in an iframe and plays the Rust side
      const stage = window.parent !== window && window.parent.stageApi;
      if (stage) return stage(cmd, a, window);
      if (cmd === 'hello') return { cfg: { gravity: true, answerInPet: true, sound: false, size: 1 }, mood: { state: 'idle' } };
      if (cmd === 'bounds') return { ...pos, w: 200, h: 210, floor: 500, top: 0, minX: 0, maxX: 800 };
      if (cmd === 'move_to') pos = { x: a.x, y: a.y };
      if (cmd === 'current_prompt') return window.DEMO_PROMPT || null;
      if (cmd === 'card_answer') console.log('answer', JSON.stringify(a.r));
      return null;
    },
  };
})();
