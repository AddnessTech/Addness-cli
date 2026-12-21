function target(url) {
  if (/^https:\/\/chatgpt\.com\/dots\/[a-f0-9-]{36}~[a-f0-9]{32}\/?$/i.test(url)) return "dots";
  if (/^https:\/\/claude\.ai\/duet\/?$/.test(url)) return "duet";
}

async function badge(tabId, text, title) {
  try {
    await chrome.action.setBadgeText({tabId, text});
    await chrome.action.setTitle({tabId, title: "Addness Direct — " + title});
  } catch { /* Tab closed. */ }
}

const connections = new Map();
chrome.action.onClicked.addListener(async tab => {
  try {
    await chrome.tabs.sendMessage(tab.id,{command:"toggle"});
  } catch {
    await badge(tab.id,"!","タブを読み直してから再度接続してください");
  }
});

chrome.runtime.onConnect.addListener(port => {
  const sender = port.sender;
  const agent = target(sender?.url);
  const tabId = sender?.tab?.id;
  if (!agent || sender.id !== chrome.runtime.id || sender.frameId !== 0 ||
      !tabId || port.name !== agent || connections.has(agent)) {
    port.disconnect();
    return;
  }
  connections.set(agent, port);
  const host = chrome.runtime.connectNative("com.addness.direct." + agent);
  function stop(error) {
    if (connections.get(agent) !== port) return;
    connections.delete(agent);
    port.disconnect();
    host.disconnect();
    badge(tabId, error ? "!" : "", error || "停止中");
  }
  port.onDisconnect.addListener(() => stop());
  host.onDisconnect.addListener(() => stop(chrome.runtime.lastError?.message || "受信停止。設定と有効化を確認してください"));
  port.onMessage.addListener(message => {
    if (message.ready === agent) badge(tabId,message.test ? "?" : "ON",message.test ? "接続テスト" : "待ち受け中");
    host.postMessage(message);
  });
  host.onMessage.addListener(message => {
    if (message.agent !== agent) return stop("接続先が一致しません");
    if (message.status === "request") badge(tabId,"…","返信待ち");
    port.postMessage(message);
  });
});
