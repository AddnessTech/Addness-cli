function startAddnessDirect(probe) {
  if (globalThis.addnessDisconnect) return false;
  const page = location.href;
  const agent = location.hostname === "claude.ai" ? "duet" : "dots";
  const visible = el => el.getClientRects().length && getComputedStyle(el).visibility !== "hidden" &&
    !el.closest('[aria-hidden="true"],[inert]');
  const label = el => el.getAttribute("aria-label") || el.getAttribute("placeholder") || "";
  const status = document.createElement("div");
  status.setAttribute("role","status");
  status.style.cssText = "position:fixed;right:12px;bottom:42px;z-index:2147483600;padding:4px 9px;background:#153a39;color:white;font:12px system-ui;border-radius:6px;pointer-events:none";
  controls.append(status);
  function show(text) { status.textContent = "Addness Direct · " + text; }
  function end(text) {
    show(text);
    setTimeout(() => status.remove(), 8000);
  }
  function editor() {
    if (location.href !== page || document.querySelector('[role="dialog"][aria-modal="true"]')) return null;
    const selector = agent === "dots" ? '[contenteditable="true"]' : 'textarea';
    const expected = agent === "dots" ? /^(Message|メッセージ|メッセージを送信)$/ :
      /^(Message Claude Duet|Claude Duet\s*にメッセージを送信)$/;
    const candidates = [...document.querySelectorAll(selector)].filter(el =>
      visible(el) && expected.test(label(el)) && !el.disabled && !el.readOnly);
    return candidates.length === 1 ? candidates[0] : null;
  }
  const value = el => (el.value ?? el.innerText).replaceAll("\r","").trim();
  const clean = el => el && !value(el) && !el.querySelector('img,video,[contenteditable="false"]') &&
    !document.querySelector('input[type="file"]:valid:not(:optional)') &&
    ![...document.querySelectorAll('input[type="file"]')].some(input => input.files?.length);
  if (!clean(editor())) return end("入力欄と下書きを確認してください");
  const port = chrome.runtime.connect({name: agent});
  let closed = false, busy = false;
  function close(message) {
    if (closed) return;
    closed = true;
    clearInterval(guard);
    delete globalThis.addnessDisconnect;
    port.disconnect();
    end(message);
  }
  const guard = setInterval(() => {
    if (location.href !== page) close("移動したため停止しました");
  }, 750);
  globalThis.addnessDisconnect = () => close("停止しました");
  port.onDisconnect.addListener(() => close("停止中。AIの有効化・CLI・重複接続を確認してください"));
  const pause = ms => new Promise(resolve => setTimeout(resolve, ms));
  function buttonFor(input) {
    for (let el=input.parentElement; el && el !== document.body; el=el.parentElement) {
      const buttons = [...el.querySelectorAll("button")].filter(b => visible(b) &&
        /^(Send|Send message|送信|メッセージを送信)$/.test(label(b)) && !b.matches(':disabled,[aria-disabled="true"]'));
      if (buttons.length > 1) return null;
      if (buttons.length === 1) return buttons[0];
    }
    return null;
  }
  async function submit(prompt) {
    const input = editor();
    if (closed || !clean(input)) return false;
    input.focus();
    if (!clean(input) || input !== editor()) return false;
    if (agent === "duet") {
      Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,"value").set.call(input,prompt);
      input.dispatchEvent(new InputEvent("input",{bubbles:true,inputType:"insertText",data:prompt}));
    } else {
      document.execCommand("insertText",false,prompt);
    }
    for (let attempt=0; attempt<15; attempt++) {
      await pause(100);
      if (closed || input !== editor() || value(input).replace(/\n+/g,"\n") !== prompt.trim().replace(/\n+/g,"\n")) return false;
      const button = buttonFor(input);
      if (button) {
        button.click();
        return true;
      }
    }
    return false;
  }
  function findAnswer(marker) {
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    const endMarker = "END-" + marker;
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (!node.data.trimStart().startsWith(marker)) continue;
      for (let el = node.parentElement; el && el !== document.body; el=el.parentElement) {
        if (el.closest('textarea,[contenteditable="true"],[data-message-author-role="user"],[aria-label="あなた"],[aria-label="You"]')) break;
        if (!visible(el)) continue;
        const text = el.innerText?.trim();
        if (!text?.startsWith(marker)) break;
        if (!text.endsWith(endMarker)) continue;
        const body = text.slice(marker.length,-endMarker.length).trim();
        if (body && !body.includes(marker)) return marker + "\n" + body + "\n" + endMarker;
      }
    }
    return null;
  }
  function ready() {
    if (closed || !editor()) return close("入力欄を確認できないため停止しました");
    show(probe ? "接続テスト中" : "待ち受け中");
    port.postMessage({ready:agent,test:probe});
  }
  port.onMessage.addListener(async message => {
    if (closed || message.agent !== agent) return close("接続先が一致しません");
    if (message.status === "stop") return close("停止しました");
    if (message.status === "verified") return close("接続テスト成功");
    if (message.status === "unconfirmed") return close("送信か回答の照合に失敗しました");
    if (message.status === "idle" || message.status === "replied") return ready();
    if (busy || message.status !== "request" || !/^ADDNESS-[a-f0-9]{32}$/.test(message.marker)) return close("接続を確認してください");
    busy = true;
    show("送信準備中");
    let answer = null;
    try {
      if (await submit(message.prompt)) {
        show("回答待ち");
        const until = Date.now() + 55000;
        while (!closed && location.href === page && Date.now() < until) {
          await pause(600);
          if (closed || !editor()) break;
          answer = findAnswer(message.marker);
          if (answer) break;
        }
      }
    } finally {
      busy = false;
      if (!closed) {
        show(answer ? "返信中" : "送信または回答を確認できません");
        port.postMessage({answer});
      }
    }
  });
  ready();
  return true;
}

function togglePanel() {
  if (globalThis.addnessDisconnect) return globalThis.addnessDisconnect();
  if (globalThis.cancelAddnessPanel) return globalThis.cancelAddnessPanel();
  const page = location.href;
  const agent = /^https:\/\/chatgpt\.com\/dots\/[a-f0-9-]{36}~[a-f0-9]{32}\/?$/i.test(page) ?
    "ChatGPT Dots" : /^https:\/\/claude\.ai\/duet\/?$/.test(page) ? "Claude Duet" : "";
  if (!agent) return;
  const host = document.createElement("div");
  host.style.cssText = "all:initial;position:fixed;right:18px;top:66px;z-index:2147483600";
  const root = host;
  const style = document.createElement("style");
  style.textContent = "section{box-sizing:border-box;width:300px;padding:18px;border:1px solid #c8d8d2;border-radius:14px;color:#173731;background:white;box-shadow:0 8px 32px #10242226;font:13px/1.55 system-ui}strong{font-size:16px}p{margin:9px 0 16px}button{display:block;font:inherit;font-weight:600;cursor:pointer;width:100%;padding:8px;border-radius:7px;background:white;color:#173731;border:1px solid #cadbd9;margin-top:7px}button:first-of-type{background:#126752;color:white}button:last-of-type{border:0}";
  root.append(style);
  const panel = document.createElement("section");
  root.append(panel);
  function add(tag, text) {
    const el = document.createElement(tag);
    el.textContent = text;
    panel.append(el);
    return el;
  }
  add("strong","Addness Direct · " + agent);
  add("p","本人宛のメンションをこの会話に送り、回答を元の部屋に返します。テストでは計算問題を1通送ります。");
  function cancel() {
    host.remove();
    delete globalThis.cancelAddnessPanel;
    clearTimeout(timer);
  }
  const timer = setTimeout(cancel, 60000);
  globalThis.cancelAddnessPanel = cancel;
  for (const [title,probe] of [["待ち受けを開始",false],["接続テストを送る",true],["閉じる",null]]) {
    add("button",title).onclick = event => {
      if (!event.isTrusted) return;
      cancel();
      if (probe !== null && location.href === page) startAddnessDirect(probe);
    };
  }
  controls.append(host);
}

const initialPage = location.href;
const anchor = document.createElement("div");
anchor.style.cssText = "position:fixed;bottom:8px;right:12px;z-index:2147483599";
const toggle = document.createElement("button");
toggle.style.cssText = "font:12px system-ui;border:1px solid #accbc0;padding:5px 10px;color:#154832;background:#eff9f4;cursor:pointer;border-radius:7px";
toggle.textContent = "Addness Direct";
toggle.addEventListener("click", event => {
  if (event.isTrusted && location.href === initialPage) togglePanel();
});
const controls = anchor.attachShadow({mode:"closed"});
controls.append(toggle);
document.body.append(anchor);
chrome.runtime.onMessage.addListener((msg,sender) => {
  if (sender.id === chrome.runtime.id && msg.command === "toggle" && location.href === initialPage) togglePanel();
});
setInterval(() => {
  if (location.href !== initialPage) globalThis.cancelAddnessPanel?.();
  anchor.hidden = location.href !== initialPage;
  const title = globalThis.addnessDisconnect ? "Addness Direct を停止" : "Addness Direct";
  if (toggle.textContent !== title) toggle.textContent = title;
}, 1000);
