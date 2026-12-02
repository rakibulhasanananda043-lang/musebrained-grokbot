// Thin client: all state lives on the server. Live updates come over /api/events.

// Bot avatars: one solid body colour, two white eyes.
// The shape draws the body; the expression draws the eyes on top.
const EYE = "#ffffff";
const EYE_ON_WHITE = "#171717";
const rect = (x, y, w, h, rx, f) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${rx}" fill="${f}"/>`;
const circ = (cx, cy, r, f) => `<circle cx="${cx}" cy="${cy}" r="${r}" fill="${f}"/>`;
const ell = (cx, cy, rx, ry, f, rot = 0) => `<ellipse cx="${cx}" cy="${cy}" rx="${rx}" ry="${ry}" fill="${f}" transform="rotate(${rot} ${cx} ${cy})"/>`;
const path = (d, f, round = 0) => `<path d="${d}" fill="${f}"${round ? ` stroke="${f}" stroke-width="${round}" stroke-linejoin="round"` : ""}/>`;
// One eye: a white capsule centred at (x, y), tilted by rot degrees.
const eyecap = (x, y, len, w, f, rot = 0) => `<rect x="${-w / 2}" y="${-len / 2}" width="${w}" height="${len}" rx="${w / 2}" fill="${f}" transform="translate(${x} ${y}) rotate(${rot})"/>`;
const dot = (x, y, r, f) => circ(x, y, r, f);
// A stroked arc eye: up = ∩ (happy), down = ∪ (sleepy).
const arc = (x, y, r, f, up = 1) => `<path d="M${x - r} ${y} Q${x} ${y - up * 2 * r} ${x + r} ${y}" fill="none" stroke="${f}" stroke-width="2.7" stroke-linecap="round"/>`;
const chev = (x, y, f, dir = 1) => `<path d="M${x - dir * 3.2} ${y - 3.6} L${x + dir * 3.2} ${y} L${x - dir * 3.2} ${y + 3.6}" fill="none" stroke="${f}" stroke-width="2.7" stroke-linecap="round" stroke-linejoin="round"/>`;

// Eyes sit around the middle of the body; each expression is (eye colour) => SVG.
const EXPRESSIONS = {
  neutral: (f) => eyecap(28.5, 18.5, 7.4, 3.4, f, -16) + eyecap(34.8, 17.6, 7.4, 3.4, f, -16),
  attentive: (f) => dot(18.5, 23, 2.7, f) + dot(29.5, 23, 2.7, f),
  surprised: (f) => dot(18, 21, 3.4, f) + dot(30, 21, 3.4, f),
  excited: (f) => eyecap(18.5, 20, 8, 3.4, f, -24) + eyecap(29.5, 20, 8, 3.4, f, 24),
  happy: (f) => arc(18.5, 24.5, 3.6, f, 1) + arc(29.5, 24.5, 3.6, f, 1),
  laughing: (f) => chev(18.5, 23, f, 1) + chev(29.5, 23, f, -1),
  angry: (f) => eyecap(18.5, 23.5, 8, 3.4, f, 30) + eyecap(29.5, 23.5, 8, 3.4, f, -30),
  sad: (f) => eyecap(18.5, 25, 8, 3.4, f, -30) + eyecap(29.5, 25, 8, 3.4, f, 30),
  scared: (f) => dot(15, 20, 2.2, f) + dot(33, 20, 2.2, f),
  suspicious: (f) => eyecap(18, 21.5, 7, 3.2, f) + eyecap(29.5, 24.5, 6, 3.2, f),
  confused: (f) => dot(18.5, 20, 2.6, f) + eyecap(29.5, 25.5, 7, 3.2, f, 12),
  curious: (f) => eyecap(21.5, 22, 7.6, 3.4, f, -6) + eyecap(32.5, 22, 7.6, 3.4, f, -6),
  proud: (f) => eyecap(18.5, 21.5, 6.5, 3.4, f, 90) + eyecap(29.5, 21.5, 6.5, 3.4, f, 90),
  shy: (f) => eyecap(16.5, 26.5, 6.5, 3.2, f, -18) + eyecap(26.5, 26.5, 6.5, 3.2, f, -18),
  unimpressed: (f) => eyecap(18.5, 24, 7, 2.8, f, 90) + eyecap(29.5, 24, 7, 2.8, f, 90),
  sleepy: (f) => arc(18.5, 22, 3.4, f, -1) + arc(29.5, 22, 3.4, f, -1),
};

// Bodies only; the eyes come from the expression.
const SHAPES = {
  circle: (k) => circ(24, 24, 17, k),
  pebble: (k) => ell(24, 25, 19.5, 15.5, k, -8),
  squircle: (k) => rect(7, 7, 34, 34, 11, k),
  capsule: (k) => rect(10, 5, 28, 38, 14, k),
  triangle: (k) => path("M24 8L42 40H6Z", k, 9),
  hexagon: (k) => path("M24 6L40.5 15.5V32.5L24 42L7.5 32.5V15.5Z", k, 6),
  cloud: (k) => circ(15, 27, 10, k) + circ(26, 22, 12, k) + circ(35, 29, 9, k) + rect(5, 27, 38, 15, 7.5, k),
  droplet: (k) => path("M24 6c9 0 15 12 17 22 2 10-6 15-17 15S5 38 7 28C9 18 15 6 24 6z", k),
};
// Shapes from before this robot set, so existing Bots keep a similar look.
const OLD_SHAPES = { waddle: "circle", round: "circle", drop: "droplet", bean: "capsule", onigiri: "triangle", peanut: "pebble", square: "squircle", jelly: "pebble", gem: "hexagon", gear: "hexagon", heart: "circle", star: "hexagon", flower: "hexagon", scallop: "hexagon", splat: "hexagon", blob: "pebble", egg: "droplet", wide: "capsule", pentagon: "hexagon" };

// ring: draw a selection outline that follows the shape.
function avatar(color, shape = "circle", size = 48, ring = false, expression = "neutral") {
  const draw = SHAPES[shape] ?? SHAPES[OLD_SHAPES[shape]] ?? SHAPES.circle;
  let eyes = (EXPRESSIONS[expression] ?? EXPRESSIONS.neutral)(color === "#ffffff" || color === "#f5f5f5" ? EYE_ON_WHITE : EYE);
  if ((SHAPES[shape] ? shape : OLD_SHAPES[shape]) === "droplet") eyes = `<g transform="translate(-5 9)"><g transform="translate(24 24) scale(0.8) translate(-24 -24)">${eyes}</g></g>`; // the droplet's tip is narrow: shrink the eyes into the body
  const scaled = (k, s) => `<g transform="translate(24 24) scale(${k}) translate(-24 -24)">${s}</g>`;
  const body = draw(color) + eyes;
  // Near-black bodies get a faint outline in dark mode (see .avatar.dark-body).
  const dark = /^#[0-9a-f]{6}$/i.test(color) && [1, 3, 5].every((i) => parseInt(color.slice(i, i + 2), 16) < 0x30);
  return `<svg class="avatar${dark ? " dark-body" : ""}" viewBox="0 0 48 48" width="${size}" height="${size}" style="stroke:none;width:${size}px;height:${size}px;overflow:visible">
    ${ring ? scaled(1.1, draw("#4a4a4a")) + scaled(1.02, draw("#1f1f1f")) + scaled(.86, body) : body}
  </svg>`;
}
// A Bot's picture: a custom image if it has one, else its shape avatar.
function avatarFor(b, size = 48) {
  if (b?.avatarImage) return `<img class="avatar-img" src="${b.avatarImage}" width="${size}" height="${size}" alt="" style="width:${size}px;height:${size}px;border-radius:50%;object-fit:cover;flex-shrink:0">`;
  return avatar(b.color, b.shape, size, false, b.expression);
}

const $ = (id) => document.getElementById(id);
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

// Small, safe Markdown: escape first, then add formatting.
function md(src) {
  const blocks = [];
  let s = esc(src).replace(/```[^\n]*\n([\s\S]*?)```/g, (_, code) => `\u0000${blocks.push(code) - 1}\u0000`);
  const inline = (t) => t
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/(^|[^*])\*([^*\n]+)\*/g, "$1<em>$2</em>")
    .replace(/\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g, '<a href="$2" target="_blank" rel="noopener">$1</a>')
    .replace(/(^|[\s(])(https?:\/\/[^\s<)]+)/g, '$1<a href="$2" target="_blank" rel="noopener">$2</a>');
  return s.split(/\n{2,}/).map((para) => {
    const lines = para.split("\n");
    if (/^\u0000\d+\u0000$/.test(para.trim())) return para.trim();
    if (lines.every((l) => /^\s*[-*] /.test(l))) return `<ul>${lines.map((l) => `<li>${inline(l.replace(/^\s*[-*] /, ""))}</li>`).join("")}</ul>`;
    if (lines.every((l) => /^\s*\d+[.)] /.test(l))) return `<ol>${lines.map((l) => `<li>${inline(l.replace(/^\s*\d+[.)] /, ""))}</li>`).join("")}</ol>`;
    const h = para.match(/^#{1,4} (.*)$/);
    if (h && lines.length === 1) return `<p><strong>${inline(h[1])}</strong></p>`;
    return `<p>${lines.map(inline).join("<br>")}</p>`;
  }).join("").replace(/\u0000(\d+)\u0000/g, (_, i) => `<pre><code>${blocks[i]}</code></pre>`);
}

// Bot colours against the current theme.
const lumOf = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
  .reduce((a, c, i) => a + c * [0.2126, 0.7152, 0.0722][i], 0);
const isDark = () => document.documentElement.dataset.theme === "dark";
// Visible as text/fill on the page background?
const readable = (hex) => (isDark() ? lumOf(hex) > 0.2 : lumOf(hex) < 0.75);
function setBotColor(hex) {
  const s = document.documentElement.style;
  if (!hex) { s.removeProperty("--bot-color"); s.removeProperty("--bot-text"); return; }
  const fill = readable(hex) ? hex : (isDark() ? "#2e2e2e" : "#171717");
  s.setProperty("--bot-color", fill);
  s.setProperty("--bot-text", lumOf(fill) > 0.75 ? "#171717" : "#ffffff");
}

async function api(method, path, body) {
  const res = await fetch(path, {
    method,
    headers: body ? { "content-type": "application/json" } : {},
    body: body ? JSON.stringify(body) : undefined,
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
  return data;
}

// State
let me = { name: "" };
let harnesses = [];
let defaultHarness = "claude";
let bots = [];
const messages = {}; // botId -> array, loaded on first open
const drafts = {}; // botId -> streaming text
let activeId = localStorage.getItem("activeBot");
let filter = "";
let showHidden = false;
let groups = [];
const groupMessages = {}; // chatId -> array, loaded on first open
let activeGroupId = null;
let ALL_APPS = [];
let CONNECTED = []; // apps that are really connected (Claude connectors)

const bot = (id) => bots.find((b) => b.id === id);
const primary = () => bots.find((b) => b.primary);
const groupChat = (id) => groups.find((g) => g.id === id);

function upsertGroup(g) {
  const i = groups.findIndex((x) => x.id === g.id);
  if (i >= 0) groups[i] = { ...groups[i], ...g }; else groups.push(g);
}

function avatarStack(g, size) {
  const ms = (g.members || []).map((id) => bot(id)).filter(Boolean).slice(0, 3);
  return `<span class="avatar-stack">${ms.map((b) => `<span class="stack-item">${avatarFor(b, size)}</span>`).join("")}</span>`;
}

function upsertBot(b) {
  const i = bots.findIndex((x) => x.id === b.id);
  if (i >= 0) bots[i] = { ...bots[i], ...b }; else bots.push(b);
}

// Sidebar
function renderSidebar() {
  const p = primary();
  $("primary-bot").innerHTML = p ? `<div class="avatar-wrap">${avatarFor(p, 82)}
    <span class="badge"><svg viewBox="0 0 24 24"><path d="M12 2l3 7 7 .6-5.3 4.7 1.6 7.2L12 17.8 5.7 21.5l1.6-7.2L2 9.6 9 9z"/></svg></span>
    ${p.unread && p.id !== activeId ? '<span class="unread"></span>' : ""}</div>
    <span>${esc(p.name)}</span>` : "";
  $("primary-bot").classList.toggle("active", p?.id === activeId && !activeGroupId);

  const q = filter.toLowerCase();
  const glist = groups.filter((g) => !q || g.name.toLowerCase().includes(q));
  $("group-list").innerHTML = glist.map((g) => `<button class="bot-row ${g.id === activeGroupId ? "active" : ""}" data-gid="${g.id}">
      ${avatarStack(g, 34)}
      <div class="meta"><div class="name">${esc(g.name)}</div>
        <div class="preview">${esc(g.preview || "")}</div></div>
      ${g.lastAt ? `<span class="row-time">${rowTime(g.lastAt)}</span>` : ""}
      ${g.unread && g.id !== activeGroupId ? '<span class="unread"></span>' : ""}
    </button>`).join("");

  const list = bots.filter((b) => !b.primary && b.hidden === showHidden)
    .filter((b) => !q || b.name.toLowerCase().includes(q) || (b.preview || "").toLowerCase().includes(q));
  $("bot-list").innerHTML = list.map((b) => `<button class="bot-row ${b.id === activeId && !activeGroupId ? "active" : ""}" data-id="${b.id}">
      ${avatarFor(b, 52)}
      <div class="meta"><div class="name">${esc(b.name)}</div>
        <div class="preview">${b.working ? `<em>${esc(b.status || "Working")}…</em>` : esc(b.preview || "")}</div></div>
      ${b.lastAt ? `<span class="row-time">${rowTime(b.lastAt)}</span>` : ""}
      ${b.unread && b.id !== activeId ? '<span class="unread"></span>' : ""}
    </button>`).join("") || (showHidden ? '<div class="empty">No hidden Bots.</div>' : "");

  const rail = [p, ...bots.filter((b) => !b.primary && !b.hidden)].filter(Boolean).slice(0, 8);
  $("bot-rail").innerHTML = rail.map((b) => `<button class="rail-bot ${b.id === activeId ? "active" : ""}" data-id="${b.id}">
      ${avatarFor(b, 62)}<span>${esc(b.name.split(" ")[0])}</span></button>`).join("");

  const hidden = bots.filter((b) => b.hidden).length;
  $("hidden-label").textContent = showHidden ? "Back to Bots" : "Hidden Bots";
  $("hidden-count").textContent = showHidden ? "" : hidden;
  $("me-name").textContent = me.name;
  $("me-avatar").textContent = (me.name || "?")[0].toUpperCase();
}

// Chat
const ACTIONS = `<div class="actions">
  <button title="React" data-act="react" data-emoji="👍">👍</button>
  <button title="React" data-act="react" data-emoji="❤️">❤️</button>
  <button title="React" data-act="react" data-emoji="😂">😂</button>
  <button title="Reply" data-act="reply"><svg viewBox="0 0 24 24"><path d="M9 17l-5-5 5-5"/><path d="M4 12h9a7 7 0 0 1 7 7v1"/></svg></button>
  <button title="Copy" data-act="copy"><svg viewBox="0 0 24 24"><rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"/></svg></button>
  <button title="Good work — the Bot learns from this" data-act="good"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M8.5 12.5l2.5 2.5 4.5-5"/></svg></button>
  <button title="Needs work — the Bot learns from this" data-act="bad"><svg viewBox="0 0 24 24"><path d="M5 21V4"/><path d="M5 4h12l-2.5 4L17 12H5"/></svg></button>
</div>`;

const rxHtml = (m) => {
  const rx = Object.entries(m.reactions || {});
  return rx.length ? `<div class="reactions">${rx.map(([e, n]) => `<span class="rx-chip">${e} ${n}</span>`).join("")}</div>` : "";
};

// "30 6 * * *" -> "Every day around 6:30 AM"
function humanCron(c) {
  const p = String(c || "").trim().split(/\s+/);
  if (p.length !== 5) return c || "";
  const [mi, ho, dom, , dow] = p;
  const days = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
  const time = (() => {
    if (/^\d+$/.test(ho) && /^\d+$/.test(mi)) {
      let h = +ho;
      const ap = h >= 12 ? "PM" : "AM";
      h = h % 12 || 12;
      return `around ${h}:${String(+mi).padStart(2, "0")} ${ap}`;
    }
    if (ho.startsWith("*/")) return `every ${ho.slice(2)} hours`;
    if (mi.startsWith("*/")) return `every ${mi.slice(2)} minutes`;
    if (ho === "*") return "every hour";
    return "";
  })();
  let day = "Every day";
  if (dow === "1-5") day = "Weekdays";
  else if (/^\d$/.test(dow)) day = `Every ${days[+dow]}`;
  else if (/^\d(,\d)+$/.test(dow)) day = dow.split(",").map((d) => days[+d].slice(0, 3)).join(", ");
  else if (/^\d+$/.test(dom)) day = `On day ${dom} of the month`;
  return time ? `${day} ${time}` : c;
}

function rowTime(ts) {
  const d = new Date(ts);
  const today = new Date(); today.setHours(0, 0, 0, 0);
  const day = new Date(d); day.setHours(0, 0, 0, 0);
  const diff = (today - day) / 86400000;
  if (diff === 0) return d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  if (diff === 1) return "Yesterday";
  return d.toLocaleDateString([], { month: "short", day: "numeric" });
}

function when(ts) {
  const d = new Date(ts);
  const today = new Date(); today.setHours(0, 0, 0, 0);
  const day = new Date(d); day.setHours(0, 0, 0, 0);
  const diff = (today - day) / 86400000;
  const time = d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  if (diff === 0) return `Today ${time}`;
  if (diff === 1) return `Yesterday ${time}`;
  return `${d.toLocaleDateString([], { month: "short", day: "numeric" })} ${time}`;
}

const qPicks = {}; // messageId -> Set of option indexes (multi-select, before Done)

function renderQuestion(m) {
  const q = m.question;
  const answered = q.picked != null || q.picks != null || q.answerText != null;
  if (answered && !q.handoff) {
    const chips = [];
    if (q.picked != null) chips.push(`${"ABCDEF"[q.picked]} · ${q.options[q.picked] ?? ""}`);
    if (q.picks) for (const k of q.picks) chips.push(`${"ABCDEF"[k]} · ${q.options[k] ?? ""}`);
    if (q.answerText != null) chips.push(q.answerText);
    return `<div class="msg-row bot"><div class="answered-card">
      <div class="a-q">${esc(q.title)}</div>
      ${chips.map((c) => `<span class="a-chip">${esc(c)}</span>`).join("")}
    </div></div>`;
  }
  const picks = qPicks[m.id] || new Set();
  const other = q.allowOther !== false && !q.handoff;
  return `<div class="msg-row bot"><div class="bubble question ${answered ? "answered" : ""}" data-id="${m.id}">
    <h4>${esc(q.title)}</h4>
    ${q.multiSelect ? `<div class="q-sub">Choose all that apply</div>` : ""}
    ${q.handoff && q.picked == null ? `<button class="open-screen">Open screen</button>` : ""}
    ${q.options.map((o, k) => `<button class="option ${q.picked === k || picks.has(k) ? "picked" : ""}" data-k="${k}">
      <span class="key">${"ABCDEF"[k]}</span>${esc(o)}</button>`).join("")}
    ${other ? `<button class="option" data-other="1"><span class="key">${"ABCDEF"[q.options.length] || "…"}</span>Something else</button>` : ""}
    ${q.multiSelect && !answered ? `<div class="q-foot"><button class="q-btn" data-act="qdone">Done</button></div>` : ""}
  </div></div>`;
}

function renderMessage(m, prev) {
  let out = !prev || m.at - prev.at > 30 * 60000 ? `<div class="timestamp">${when(m.at)}</div>` : "";
  if (m.role === "system") return out + `<div class="event-line">${esc(m.text)}</div>`;
  if (m.role === "routine") return out + `<div class="timestamp routine">Routine · ${esc(m.text)}</div>`;
  if (m.role === "peer" || m.role === "reply") {
    const who = bot(m.fromBot)?.name || "another Bot";
    const label = m.role === "peer" ? `From ${esc(who)}` : `Reply from ${esc(who)}`;
    return out + `<div class="msg-row peer"><div class="bubble"><div class="from">${label}</div>${md(m.text)}</div></div>`;
  }
  if (m.role === "user") return out + `<div class="msg-row user"><div>${userBubble(m.text)}${rxHtml(m)}</div></div>`;
  if (m.text) {
    out += `<div class="msg-row bot" data-id="${m.id}"><div><div class="bubble ${m.error ? "error" : ""}">${md(m.text)}</div>${rxHtml(m)}</div>${ACTIONS}</div>`;
  }
  if (m.question) out += renderQuestion(m);
  return out;
}

function renderGroupMessage(m, prev) {
  if (m.role === "user") return `<div class="msg-row user"><div>${userBubble(m.text)}</div></div>`;
  if (m.role === "system") return `<div class="event-line">${esc(m.text)}</div>`;
  const b = bot(m.botId);
  const showName = !prev || prev.botId !== m.botId || prev.role === "user";
  // A Bot colour too close to the background would make its name invisible.
  const nameColor = b && readable(b.color) ? b.color : "var(--text)";
  const head = showName && b ? `<div class="g-head">${avatarFor(b, 22)}<span class="g-name" style="color:${nameColor}">${esc(b.name)}</span></div>` : "";
  return `<div class="msg-row bot">${head}<div><div class="bubble ${m.error ? "error" : ""}">${md(m.text)}</div></div></div>`;
}

function renderGroupChat(keepScroll) {
  const g = groupChat(activeGroupId);
  const el = $("messages");
  if (!g) { el.innerHTML = ""; return; }
  const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
  const members = (g.members || []).map((id) => bot(id)).filter(Boolean);
  $("bot-pill").innerHTML = `${avatarStack(g, 20)}<span>${esc(g.name)}</span>`;
  $("header-summary").textContent = members.map((b) => b.name).join(", ");
  setBotColor(null); // group chats use the neutral theme colours
  $("input").placeholder = `Message ${g.name}`;
  const list = groupMessages[g.id] || [];
  el.innerHTML = list.map((m, i) => renderGroupMessage(m, list[i - 1])).join("");
  if (!keepScroll || atBottom) scrollToBottom(); else updateScrollBtn();
}

function renderChat(keepScroll) {
  if (activeGroupId) return renderGroupChat(keepScroll);
  const b = bot(activeId);
  if (!b) { $("messages").innerHTML = ""; return; }
  const el = $("messages");
  const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
  $("bot-pill").innerHTML = `${avatarFor(b, 30)}<span>${esc(b.name)}</span>`;
  $("input").placeholder = `Message ${b.name}`;
  // The Bot's colour tints your bubbles and the send button in its chat.
  setBotColor(b.color);
  const lastUser = [...(messages[b.id] || [])].reverse().find((m) => m.role === "user");
  $("header-summary").textContent = b.working ? (b.status || "Working") + "…" : (lastUser ? lastUser.text.replace(/\s+/g, " ").slice(0, 80) : "");
  const lastMsg = (messages[b.id] || []).at(-1);
  const openQ = lastMsg?.question && lastMsg.question.picked == null && lastMsg.question.picks == null && lastMsg.question.answerText == null;
  $("input").placeholder = openQ ? "Type your answer, or talk about something else" : `Message ${b.name}`;
  const list = messages[b.id] || [];
  let html = list.map((m, i) => renderMessage(m, list[i - 1])).join("");
  if (b.working) {
    const draft = drafts[b.id];
    if (draft) html += `<div class="msg-row bot"><div class="bubble">${md(draft)}</div></div>`;
    html += `<div class="msg-row bot"><div class="bubble typing"><span></span><span></span><span></span>
      <em class="status">${esc(b.status || "Working")}</em><button class="stop" id="stop">Stop</button></div></div>`;
  }
  el.innerHTML = html;
  if (!keepScroll || atBottom) scrollToBottom(); else updateScrollBtn();
}

let newCount = 0;
const SCROLL_SVG = `<svg viewBox="0 0 24 24"><path d="M12 4v13M6 12l6 6 6-6"/></svg>`;

function scrollToBottom() {
  const el = $("messages");
  el.scrollTop = el.scrollHeight;
  newCount = 0;
  updateScrollBtn();
}

function updateScrollBtn() {
  const el = $("messages");
  const away = el.scrollHeight - el.scrollTop - el.clientHeight > 80;
  if (!away) newCount = 0;
  const btn = $("scroll-down");
  btn.classList.toggle("show", away);
  btn.classList.toggle("pill", newCount > 0);
  btn.innerHTML = newCount > 0 ? `${newCount} new message${newCount > 1 ? "s" : ""}` : SCROLL_SVG;
}

async function open(id) {
  if (!bot(id)) id = primary()?.id;
  if (!id) return;
  activeGroupId = null;
  activeId = id;
  document.body.classList.add("show-chat");
  localStorage.setItem("activeBot", id);
  if (!messages[id]) messages[id] = await api("GET", `/api/bots/${id}/messages`);
  markRead();
  render();
  if (details.open) openDetails(); // load the new Bot's routines
  if (!$("screen").hidden) loadScreen();
}

function markRead() {
  const b = bot(activeId);
  if (b?.unread && document.hasFocus()) {
    b.unread = false;
    api("POST", `/api/bots/${b.id}/read`).catch(() => {});
  }
}

async function sendText(text, answer) {
  const b = bot(activeId);
  if (!b || !text) return;
  try {
    await api("POST", `/api/bots/${b.id}/messages`, { text, answer });
  } catch (err) {
    alert(err.message);
  }
}

async function openGroup(id) {
  const g = groupChat(id);
  if (!g) return;
  activeGroupId = id;
  document.body.classList.add("show-chat");
  if (details.open) closeDetails();
  if (!groupMessages[id]) groupMessages[id] = await api("GET", `/api/groups/${id}/messages`);
  if (g.unread) {
    g.unread = false;
    api("POST", `/api/groups/${id}/read`).catch(() => {});
  }
  render();
}

async function sendGroupText(text) {
  const g = groupChat(activeGroupId);
  if (!g || !text) return;
  try {
    const m = await api("POST", `/api/groups/${g.id}/messages`, { text });
    const list = (groupMessages[g.id] ??= []);
    if (!list.some((x) => x.id === m.id)) list.push(m);
    render(true);
  } catch (err) {
    alert(err.message);
  }
}

function render(keepScroll) {
  renderSidebar();
  renderChat(keepScroll);
  renderModelBar();
  if (details.open && document.activeElement?.id !== "d-name") renderDetails();
}

// Model and effort picker above the input. One list with every model this
// server can run, grouped by provider; picking one also switches the Bot's
// engine (Claude Code, Codex or Pi). Saved on the Bot, so each Bot keeps its own.
const modelLists = {}; // harness -> Promise<[{id, label, efforts}]>
let modelBarKey = "";
const cap = (s) => s.charAt(0).toUpperCase() + s.slice(1);
const ENGINE = { claude: "Claude", codex: "ChatGPT", pi: "Pi" };
// Pi model ids are "provider/model": show the provider as the group.
const PI_GROUPS = { "omni-groq": "Groq", "omni-gemini": "Gemini", "omni-openrouter": "OpenRouter", ollama: "Local (Ollama)" };
const groupOf = (h, m) => h === "pi" ? (PI_GROUPS[m.id.split("/")[0]] || cap(m.id.split("/")[0])) : (ENGINE[h] || cap(h));
const shortLabel = (h, m) => h === "pi" ? m.id.split("/").slice(1).join("/") : m.label;
const optVal = (h, id) => `${h}::${id}`;

function allModels() {
  for (const h of harnesses) modelLists[h] ??= api("GET", `/api/harnesses/${h}/models`).catch(() => []);
  return Promise.all(harnesses.map(async (h) => ({ h, list: await modelLists[h] })));
}

async function renderModelBar() {
  const first = bot(activeId);
  if (!first) return;
  const lists = await allModels();
  const b = bot(activeId); // re-read: the Bot may have changed while loading
  if (!b || b.id !== first.id) return;
  const key = [b.id, b.harness, b.model, b.effort, lists.map((x) => x.list.length).join(",")].join("|");
  if (key === modelBarKey) return;
  modelBarKey = key;

  const own = lists.find((x) => x.h === b.harness)?.list || [];
  // A Bot saved with an alias (e.g. "opus") shows as its exact model.
  const isCurrent = (m) => m.id === (b.model || "") || (b.model && m.aliases?.includes(b.model));
  const allEfforts = [...new Set(own.flatMap((m) => m.efforts))];
  let current = b.model ? own.find(isCurrent) : null;
  if (b.model && !current) current = { id: b.model, label: b.model, efforts: allEfforts };

  const groups = new Map();
  const add = (g, html) => { if (!groups.has(g)) groups.set(g, []); groups.get(g).push(html); };
  // "Default" keeps the Bot on its current engine's default model.
  add("Default", `<option value="${optVal(b.harness, "")}" ${!b.model ? "selected" : ""}>Default model (${esc(ENGINE[b.harness] || b.harness)})</option>`);
  for (const { h, list } of lists) {
    const shown = h === b.harness && current && !list.some(isCurrent) ? [...list, current] : list;
    for (const m of shown) {
      const sel = h === b.harness && current && (m === current || isCurrent(m));
      add(groupOf(h, m), `<option value="${esc(optVal(h, m.id))}" ${sel ? "selected" : ""}>${esc(shortLabel(h, m))}</option>`);
    }
  }
  $("model-select").innerHTML = [...groups].map(([g, opts]) => `<optgroup label="${esc(g)}">${opts.join("")}</optgroup>`).join("");
  const efforts = current ? current.efforts : allEfforts;
  $("effort-select").innerHTML = ["", ...efforts].map((e) =>
    `<option value="${esc(e)}" ${e === (b.effort || "") ? "selected" : ""}>${e ? cap(e) : "Default effort"}</option>`).join("");
  $("effort-select").hidden = !efforts.length;
  $("model-bar").hidden = false;
}

async function saveModel(patch) {
  const b = bot(activeId);
  if (!b) return;
  try { upsertBot(await api("PATCH", `/api/bots/${b.id}`, patch)); } catch (err) { alert(err.message); }
  modelBarKey = "";
  renderModelBar();
}

$("model-select").addEventListener("change", async (e) => {
  const b = bot(activeId);
  const [h, id] = e.target.value.split(/::(.*)/s);
  if (h !== b.harness &&
      !confirm(`Switch ${b.name} to ${ENGINE[h] || h}? It starts a fresh conversation there. Its memory, files and chat history stay.`)) {
    modelBarKey = ""; renderModelBar(); // put the picker back
    return;
  }
  const m = (await modelLists[h])?.find((x) => x.id === id);
  // Keep the effort only if the new model supports it.
  const effort = m && b.effort && m.efforts.includes(b.effort) ? b.effort : null;
  saveModel({ harness: h, model: id || null, effort });
});
$("effort-select").addEventListener("change", (e) => saveModel({ effort: e.target.value || null }));

// Live screen: the Bot's own desktop, streamed by voxl. View only until you take over.
let screenTimer = null;
let clockTimer = null;
function setTakeover(on) {
  $("screen-shield").hidden = on;
  $("screen-watch").textContent = on ? "You're in control" : "Watching";
  $("screen-take").textContent = on ? "Stop" : "Take control";
  if (on) $("screen-frame").focus();
}
async function loadScreen() {
  const id = activeId;
  $("screen-title").textContent = `${bot(id)?.name || "Bot"}'s screen`;
  const frame = $("screen-frame");
  try {
    const { url } = await api("GET", `/api/bots/${id}/screen`); // also keeps it running while you watch
    if (id !== activeId || $("screen").hidden) return;
    if (frame.dataset.url !== url) { frame.dataset.url = url; frame.src = url; setTakeover(false); }
    $("screen-msg").hidden = true;
  } catch (err) {
    frame.removeAttribute("src"); delete frame.dataset.url;
    $("screen-msg").textContent = err.message;
    $("screen-msg").hidden = false;
  }
}
function openScreen() {
  if (details.open) closeDetails(); // one right-hand panel at a time
  $("screen").hidden = false;
  loadScreen();
  clearInterval(screenTimer);
  screenTimer = setInterval(loadScreen, 60000);
  const tick = () => { $("screen-clock").textContent = new Date().toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }); };
  tick();
  clearInterval(clockTimer);
  clockTimer = setInterval(tick, 10000);
}
function closeScreen() {
  $("screen").hidden = true;
  clearInterval(screenTimer);
  clearInterval(clockTimer);
  $("screen-frame").removeAttribute("src");
  delete $("screen-frame").dataset.url;
}
$("screen-btn").addEventListener("click", () => ($("screen").hidden ? openScreen() : closeScreen()));
$("screen-close").addEventListener("click", closeScreen);
$("screen-take").addEventListener("click", () => setTakeover(!$("screen-shield").hidden));
$("screen-watch").addEventListener("click", () => setTakeover(false));

// Live updates
function connect() {
  const es = new EventSource("/api/events");
  es.onmessage = (ev) => {
    const e = JSON.parse(ev.data);
    if (e.type === "resync") return void load(true);
    if (e.type === "message") {
      const list = messages[e.message.botId];
      if (list) {
        const i = list.findIndex((m) => m.id === e.message.id);
        if (i >= 0) list[i] = e.message; else list.push(e.message);
      }
      if (e.message.role === "bot") { delete drafts[e.message.botId]; if (e.message.botId === activeId) speak(e.message.text, bot(activeId)); }
      if (e.bot) upsertBot(e.bot);
      if (e.message.botId === activeId) {
        markRead();
        const el = $("messages");
        const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
        if (!atBottom && (e.message.role === "bot" || e.message.role === "system")) newCount++;
      }
    } else if (e.type === "bot") {
      upsertBot(e.bot);
    } else if (e.type === "group") {
      upsertGroup(e.chat);
    } else if (e.type === "group-message") {
      if (e.chat) upsertGroup(e.chat);
      const list = groupMessages[e.message.chatId];
      if (list && !list.some((x) => x.id === e.message.id)) list.push(e.message);
    } else if (e.type === "group-deleted") {
      groups = groups.filter((g) => g.id !== e.chatId);
      delete groupMessages[e.chatId];
      if (activeGroupId === e.chatId) { activeGroupId = null; return void open(primary()?.id); }
    } else if (e.type === "botDeleted") {
      bots = bots.filter((b) => b.id !== e.botId);
      if (activeId === e.botId) return void open(primary()?.id);
    } else if (e.type === "draft") {
      drafts[e.botId] = e.text;
    } else if (e.type === "status") {
      const b = bot(e.botId);
      if (b) { b.working = e.working; b.status = e.status; }
      if (!e.working) delete drafts[e.botId];
    }
    render(true);
  };
  // Resync after a reconnect, in case events were missed.
  let opened = false;
  es.onopen = () => { if (opened) load(true); opened = true; };
}

let appSettings = {};

async function load(refresh) {
  const state = await api("GET", "/api/state");
  appSettings = await api("GET", "/api/settings").catch(() => ({}));
  me = state.me;
  harnesses = state.harnesses;
  defaultHarness = state.defaultHarness;
  bots = state.bots;
  groups = state.groups || [];
  ALL_APPS = await api("GET", "/api/apps").catch(() => ALL_APPS);
  api("GET", "/api/apps/connected").then((c) => { CONNECTED = c; if (!$("apps").hidden) renderApps(); if (details.open) renderDetails(); }).catch(() => {});
  if (refresh) {
    for (const id of Object.keys(messages)) messages[id] = await api("GET", `/api/bots/${id}/messages`);
    for (const id of Object.keys(groupMessages)) groupMessages[id] = await api("GET", `/api/groups/${id}/messages`).catch(() => groupMessages[id]);
  }
  const g = activeGroupId;
  await open(activeId);
  if (g && groupChat(g)) await openGroup(g);
}

// Events
$("bot-list").addEventListener("click", (e) => {
  const row = e.target.closest(".bot-row");
  if (row) open(row.dataset.id);
});
$("group-list").addEventListener("click", (e) => {
  const row = e.target.closest(".bot-row");
  if (row) openGroup(row.dataset.gid);
});
$("bot-rail").addEventListener("click", (e) => {
  const row = e.target.closest(".rail-bot");
  if (row) open(row.dataset.id);
});
$("back-btn").addEventListener("click", () => document.body.classList.remove("show-chat"));
$("primary-bot").addEventListener("click", () => open(primary()?.id));

$("messages").addEventListener("click", (e) => {
  if (e.target.closest("#stop")) return void api("POST", `/api/bots/${activeId}/stop`).catch(() => {});
  const act = e.target.closest("[data-act]");
  if (act) {
    const row = act.closest(".msg-row");
    const m = messages[activeId]?.find((x) => x.id === +(row?.dataset.id || act.closest(".question")?.dataset.id));
    if (act.dataset.act === "copy" && m) navigator.clipboard.writeText(m.text);
    if (act.dataset.act === "react" && m) {
      api("POST", `/api/messages/${m.id}/react`, { emoji: act.dataset.emoji }).catch((err) => alert(err.message));
    }
    if ((act.dataset.act === "good" || act.dataset.act === "bad") && m) {
      const good = act.dataset.act === "good";
      const note = good ? "" : (prompt(`What should ${bot(activeId)?.name || "the Bot"} do better next time?`, "") || "");
      api("POST", `/api/bots/${activeId}/feedback`, { rating: good ? "good" : "bad", note, text: m.text })
        .then(() => act.classList.add("taught")).catch((err) => alert(err.message));
    }
    if (act.dataset.act === "reply" && m) {
      $("input").value = `> ${m.text.split("\n")[0].slice(0, 120)}\n`;
      $("input").focus();
    }
    if (act.dataset.act === "qdone" && m) {
      const picks = [...(qPicks[m.id] || [])].sort((a, b) => a - b);
      if (!picks.length) return;
      m.question.picks = picks;
      delete qPicks[m.id];
      render(true);
      sendText(picks.map((k) => m.question.options[k]).join(", "), { messageId: m.id, options: picks });
    }
    if (act.dataset.act === "qsubmit" && m) {
      const ta = act.closest(".question").querySelector("textarea");
      const text = ta?.value.trim();
      if (!text) return;
      m.question.answerText = text;
      render(true);
      sendText(text, { messageId: m.id, text });
    }
    return;
  }
  if (e.target.closest(".open-screen")) return void openScreen();
  const opt = e.target.closest(".option");
  if (!opt) return;
  const card = opt.closest(".question");
  const m = messages[activeId]?.find((x) => x.id === +card.dataset.id);
  if (!m || m.question.picked != null || m.question.picks != null || m.question.answerText != null) return;
  if (opt.dataset.other) {
    card.innerHTML = `<h4>${esc(m.question.title)}</h4>
      <textarea class="q-other" rows="4" placeholder="Type your answer…"></textarea>
      <div class="q-foot"><button class="q-btn" data-act="qsubmit">Submit</button></div>`;
    card.querySelector("textarea").focus();
    return;
  }
  const k = +opt.dataset.k;
  if (m.question.multiSelect) {
    const set = (qPicks[m.id] ??= new Set());
    set.has(k) ? set.delete(k) : set.add(k);
    opt.classList.toggle("picked", set.has(k));
    return;
  }
  m.question.picked = k;
  render(true);
  sendText(m.question.options[k], { messageId: m.id, option: k });
});

$("composer").addEventListener("submit", (e) => {
  e.preventDefault();
  if (attachments.some((a) => !a.path)) return; // still uploading
  stopDictation();
  const typed = $("input").value.trim();
  const files = attachments.map((a) => `[Attached: ${a.path}]`).join("\n");
  const text = [typed || (files ? "Please look at the attached file(s)." : ""), files].filter(Boolean).join("\n\n");
  if (!text) return;
  $("input").value = "";
  attachments = [];
  renderAttachments();
  if (activeGroupId) sendGroupText(text); else sendText(text);
});

// Attachments: "+" or drag-and-drop or paste. Files upload right away; the
// message carries their paths so the Bot can open them on its computer.
let attachments = []; // { id, name, url?, path?, error? }
const ATTACH_RE = /^\[Attached: (.+)\]$/;
const fileName = (p) => p.split("/").pop();
const shownName = (n) => n.replace(/^\d{8}-\d{6}-[0-9a-f]{8}-/, "");
const IMG_RE = /\.(png|jpe?g|gif|webp)$/i;

function renderAttachments() {
  const tray = $("attach-tray");
  tray.hidden = !attachments.length;
  document.body.classList.toggle("has-attach", attachments.length > 0);
  tray.innerHTML = attachments.map((a) => `<span class="att-chip">
      ${a.preview ? `<img src="${a.preview}" alt="">` : ""}
      <span class="att-name">${esc(a.name)}</span>
      <span class="att-state">${a.error ? "failed" : a.path ? "" : "uploading…"}</span>
      <button type="button" data-unattach="${a.id}" title="Remove">✕</button></span>`).join("");
}

async function addFiles(list) {
  for (const f of list) {
    if (f.size > 25 * 1024 * 1024) { alert(`${f.name} is larger than 25 MB.`); continue; }
    const a = { id: Math.random().toString(36).slice(2), name: f.name, preview: f.type.startsWith("image/") ? URL.createObjectURL(f) : "" };
    attachments.push(a);
    renderAttachments();
    try {
      const res = await fetch(`/api/uploads?name=${encodeURIComponent(f.name)}`, { method: "POST", body: f });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
      a.path = data.path;
    } catch (err) {
      a.error = err.message;
    }
    renderAttachments();
  }
}

$("attach-btn").addEventListener("click", () => $("attach-input").click());
$("attach-input").addEventListener("change", (e) => { addFiles([...e.target.files]); e.target.value = ""; });
$("attach-tray").addEventListener("click", (e) => {
  const id = e.target.closest("[data-unattach]")?.dataset.unattach;
  if (!id) return;
  attachments = attachments.filter((a) => a.id !== id);
  renderAttachments();
});
$("input").addEventListener("paste", (e) => {
  const files = [...(e.clipboardData?.files || [])];
  if (files.length) { e.preventDefault(); addFiles(files); }
});
const chatEl = document.querySelector(".chat");
chatEl.addEventListener("dragover", (e) => { if (e.dataTransfer?.types?.includes("Files")) { e.preventDefault(); $("composer").classList.add("drag"); } });
chatEl.addEventListener("dragleave", (e) => { if (!chatEl.contains(e.relatedTarget)) $("composer").classList.remove("drag"); });
chatEl.addEventListener("drop", (e) => {
  if (!e.dataTransfer?.files?.length) return;
  e.preventDefault();
  $("composer").classList.remove("drag");
  addFiles([...e.dataTransfer.files]);
});

// A user message: its text, plus attached files shown as chips/thumbnails.
function userBubble(text) {
  const lines = text.split("\n");
  const files = lines.map((l) => l.match(ATTACH_RE)?.[1]).filter(Boolean);
  const body = lines.filter((l) => !ATTACH_RE.test(l)).join("\n").trim();
  const chips = files.map((p) => {
    const n = fileName(p), url = `/api/uploads/${encodeURIComponent(n)}`;
    return IMG_RE.test(n)
      ? `<a class="msg-file image" href="${url}" target="_blank" rel="noopener"><img src="${url}" alt="${esc(shownName(n))}"></a>`
      : `<a class="msg-file" href="${url}" target="_blank" rel="noopener">📎 ${esc(shownName(n))}</a>`;
  }).join("");
  return (chips ? `<div class="msg-files">${chips}</div>` : "") +
    (body ? `<div class="bubble">${esc(body).replace(/\n/g, "<br>")}</div>` : "");
}

// Dictation: the mic turns speech into text in the input (browser speech recognition).
const Recognition = window.SpeechRecognition || window.webkitSpeechRecognition;
let rec = null;
function stopDictation() { if (rec) { rec.stop(); } }
$("mic-btn").addEventListener("click", () => {
  if (rec) return stopDictation();
  if (!Recognition) {
    alert("Voice typing isn't supported in this browser. Use Chrome or Safari, or the microphone key on your phone keyboard.");
    return;
  }
  rec = new Recognition();
  rec.continuous = true;
  rec.interimResults = true;
  // The Bot's language (a name like "Bengali") picks the speech language; otherwise the browser's.
  const SPEECH = { English: "en-US", Bengali: "bn-BD", Bangla: "bn-BD", Hindi: "hi-IN", Urdu: "ur-PK", Arabic: "ar-SA",
    Spanish: "es-ES", French: "fr-FR", German: "de-DE", Portuguese: "pt-BR", Italian: "it-IT", Japanese: "ja-JP",
    Korean: "ko-KR", Turkish: "tr-TR", Russian: "ru-RU", Indonesian: "id-ID", Malay: "ms-MY" };
  const name = (bot(activeId)?.language || "").split(" (")[0];
  rec.lang = SPEECH[name] || navigator.language || "en-US";
  const base = $("input").value ? $("input").value.replace(/\s*$/, " ") : "";
  let finalText = "";
  rec.onresult = (ev) => {
    let interim = "";
    for (let i = ev.resultIndex; i < ev.results.length; i++) {
      const r = ev.results[i];
      if (r.isFinal) finalText += r[0].transcript; else interim += r[0].transcript;
    }
    $("input").value = base + finalText + interim;
  };
  rec.onerror = (ev) => {
    if (ev.error === "not-allowed" || ev.error === "service-not-allowed") alert("Microphone access is blocked. Allow the microphone for this site in your browser settings.");
  };
  rec.onend = () => { rec = null; $("mic-btn").classList.remove("listening"); $("input").focus(); };
  $("mic-btn").classList.add("listening");
  rec.start();
});

// New Bot window
const COLORS = ["#171717", "#906032", "#e61336", "#e85217", "#e68719", "#21d165", "#21c193", "#1e7bf2", "#7e3ff2", "#e61388", "#6a6a6a", "#ffffff"];
const nb = { color: COLORS[0], shape: "circle", expression: "neutral" };
const pickOne = (a) => a[Math.floor(Math.random() * a.length)];

function renderNewBot() {
  $("nb-preview").innerHTML = avatar(nb.color, nb.shape, 150, false, nb.expression);
  $("nb-shapes").innerHTML = Object.keys(SHAPES).map((s) =>
    `<button type="button" class="nb-shape" data-shape="${s}" title="${s}">${avatar(nb.color, s, 60, s === nb.shape, nb.expression)}</button>`).join("");
  $("nb-expressions").innerHTML = Object.keys(EXPRESSIONS).map((e) =>
    `<button type="button" class="nb-expr ${e === nb.expression ? "on" : ""}" data-expression="${e}">${avatar(nb.color, nb.shape, 42, false, e)}<span>${e}</span></button>`).join("");
  $("nb-colors").innerHTML = COLORS.map((c) =>
    `<button type="button" class="nb-color ${c === nb.color ? "on" : ""}" data-color="${c}" style="background:${c}" title="${c}"></button>`).join("");
  $("nb-create").disabled = !$("nb-name").value.trim();
}

function openNewBot() {
  Object.assign(nb, { color: pickOne(COLORS), shape: pickOne(Object.keys(SHAPES)), expression: "neutral", harness: defaultHarness });
  $("nb-name").value = "";
  $("nb-error").hidden = true;
  renderNewBot();
  $("nb").hidden = false;
  $("nb-name").focus();
}
const closeNewBot = () => { $("nb").hidden = true; };

$("new-btn").addEventListener("click", openNewBot);
$("new-btn-2").addEventListener("click", openNewBot);

// Sidebar collapse to a rail of avatars (desktop).
const setRail = (on) => { document.body.classList.toggle("rail", on); localStorage.setItem("rail", on ? "1" : ""); };
$("collapse-btn").addEventListener("click", () => setRail(true));
$("expand-btn").addEventListener("click", () => setRail(false));
if (localStorage.getItem("rail")) document.body.classList.add("rail");

// Share: copy this chat as text.
$("share-btn").addEventListener("click", async () => {
  const b = bot(activeId);
  if (!b) return;
  const lines = (messages[b.id] || []).filter((m) => m.text).map((m) =>
    `${m.role === "user" ? me.name : b.name}: ${m.text}`);
  try {
    await navigator.clipboard.writeText(lines.join("\n\n"));
    $("share-btn").textContent = "Copied";
    setTimeout(() => { $("share-btn").textContent = "Share"; }, 1500);
  } catch {}
});
$("nb-close").addEventListener("click", closeNewBot);
$("nb-cancel").addEventListener("click", closeNewBot);
$("nb").addEventListener("mousedown", (e) => { if (e.target === $("nb")) closeNewBot(); });
document.addEventListener("keydown", (e) => { if (e.key === "Escape" && !$("nb").hidden) closeNewBot(); });
$("nb-name").addEventListener("input", () => { $("nb-create").disabled = !$("nb-name").value.trim(); });
$("nb-form").addEventListener("click", (e) => {
  const t = e.target.closest("[data-shape], [data-color], [data-expression]");
  if (!t) return;
  if (t.dataset.shape) nb.shape = t.dataset.shape;
  if (t.dataset.color) nb.color = t.dataset.color;
  if (t.dataset.expression) nb.expression = t.dataset.expression;
  renderNewBot();
});
$("nb-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const name = $("nb-name").value.trim();
  if (!name) return;
  $("nb-create").disabled = true;
  try {
    const b = await api("POST", "/api/bots", { name, color: nb.color, shape: nb.shape, expression: nb.expression });
    upsertBot(b);
    closeNewBot();
    open(b.id);
  } catch (err) {
    $("nb-error").textContent = err.message;
    $("nb-error").hidden = false;
    $("nb-create").disabled = false;
  }
});

// Bot details: a right-hand panel, opened by clicking the name at the top of the chat.
const ICONS = {
  clock: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/></svg>',
  job: '<svg viewBox="0 0 24 24"><rect x="4" y="7" width="16" height="12" rx="2"/><path d="M9 7V5.5A1.5 1.5 0 0 1 10.5 4h3A1.5 1.5 0 0 1 15 5.5V7"/></svg>',
  chevron: '<svg viewBox="0 0 24 24"><path d="M9 6l6 6-6 6"/></svg>',
  trash: '<svg viewBox="0 0 24 24"><path d="M5 7h14M10 7V5h4v2M7 7l1 12h8l1-12"/></svg>',
};
const details = { open: false, tab: "activity", routines: [], library: null, voiceOpen: false, langOpen: false, avatarOpen: false, avatarTab: "bot", langFilter: "" };

const VOICES = [
  { name: "Liora", line: "Warm & clear" },
  { name: "Kepler", line: "Witty & inventive" },
  { name: "Leo", line: "Strong & assured" },
  { name: "Helio", line: "Bright & upbeat" },
  { name: "Aria", line: "Calm & composed" },
  { name: "Nova", line: "Young & lively" },
];
const LANGUAGES = ["", "English", "Bengali", "Hindi", "Urdu", "Arabic", "Spanish", "French", "German", "Portuguese", "Russian", "Italian", "Dutch", "Turkish", "Polish", "Ukrainian", "Persian", "Japanese", "Korean", "Chinese (Simplified)", "Chinese (Traditional)", "Vietnamese", "Thai", "Indonesian", "Malay", "Filipino", "Tamil", "Telugu", "Marathi", "Punjabi", "Gujarati", "Kannada", "Malayalam", "Sinhala", "Nepali", "Burmese", "Khmer", "Lao", "Swedish", "Norwegian", "Danish", "Finnish", "Greek", "Czech", "Romanian", "Hungarian", "Swahili", "Amharic", "Hausa", "Yoruba", "Igbo"];
const voiceOf = (b) => {
  const [name, speed] = (b.voice || "").split("|");
  return { name: name || "", speed: parseFloat(speed) || 1 };
};

async function openDetails() {
  details.open = true;
  if (!$("screen").hidden) closeScreen(); // one right-hand panel at a time
  details.routines = [];
  details.library = null;
  renderDetails();
  try { details.routines = await api("GET", `/api/bots/${activeId}/routines`); } catch {}
  try { details.library = await api("GET", `/api/bots/${activeId}/library`); } catch { details.library = []; }
  renderDetails();
}
function closeDetails() { details.open = false; details.voiceOpen = details.langOpen = details.avatarOpen = false; renderDetails(); }

function renderDetails() {
  const el = $("details");
  const b = bot(activeId);
  el.hidden = !details.open || !b;
  if (el.hidden) return;
  const toggle = (on, attrs) => `<button type="button" class="switch ${on ? "on" : ""}" ${attrs}><span></span></button>`;
  const v = voiceOf(b);

  const upcoming = details.routines.length
    ? `<div class="d-section"><span>Upcoming</span></div>
    <div class="d-card">${details.routines.map((r) => `<div class="d-item"><div class="d-text"><div>${esc(r.name)}</div><div class="d-sub">${esc(humanCron(r.cron))}</div></div>
        ${toggle(r.enabled, `data-routine="${r.id}" title="${r.enabled ? "Pause" : "Resume"}"`)}</div>`).join("")}</div>`
    : `<div class="d-section"><span>Suggested</span></div>
    <div class="d-card">
      <button class="d-item d-link" data-prefill="Set up a routine to ">${ICONS.clock}<span>Create a routine</span>${ICONS.chevron}</button>
      <button class="d-item d-link" data-prefill="Your job: ">${ICONS.job}<span>Give it a job</span>${ICONS.chevron}</button>
    </div>`;

  const voicePop = details.voiceOpen ? `<div class="d-pop">
      <div class="d-pop-row"><span>Voice replies</span>${toggle(!!v.name, 'id="d-voice-on"')}</div>
      ${VOICES.map((x) => `<button class="d-voice ${v.name === x.name ? "on" : ""}" data-voice="${x.name}">
        <span class="d-voice-name">${x.name}</span><span class="d-voice-line">${x.line}</span>
        <span class="d-voice-play" data-play="${x.name}">▶</span></button>`).join("")}
      <div class="d-pop-row"><span>Speed</span><input type="range" id="d-speed" min="0.5" max="2" step="0.25" value="${v.speed}"><b id="d-speed-val">${v.speed}x</b></div>
    </div>` : "";

  const langPop = details.langOpen ? `<div class="d-pop">
      <input class="d-lang-search" id="d-lang-q" placeholder="Search languages" value="${esc(details.langFilter)}">
      ${LANGUAGES.filter((l) => !details.langFilter || l.toLowerCase().includes(details.langFilter.toLowerCase())).map((l) =>
        `<button class="d-lang ${b.language === l ? "on" : ""}" data-lang="${esc(l)}">${l || "Auto-detect"}${b.language === l ? " ✓" : ""}</button>`).join("")}
    </div>` : "";

  const activity = `
    ${upcoming}
    <div class="d-section"><span>Computer</span></div>
    <div class="d-card"><button class="d-item d-computer" id="d-computer">
      <div class="d-text"><div>Bot's computer</div><div class="d-sub">${b.working ? esc(b.status || "Working") : "Asleep"}</div></div>
      <div class="d-screen ${b.working ? "awake" : ""}">${avatarFor(b, 40)}${b.working ? "" : "<i>z</i>"}</div>
    </button></div>
    <div class="d-section"><span>Voice chat</span></div>
    <div class="d-card">
      <button class="d-item d-link" id="d-voice"><span class="d-text">Voice</span><span class="d-val">${v.name ? `${v.name} · ${v.speed}x` : "Off"}</span>${ICONS.chevron}</button>
      ${voicePop}
      <button class="d-item d-link" id="d-lang"><span class="d-text">Language</span><span class="d-val">${b.language || "Auto-detect"}</span>${ICONS.chevron}</button>
      ${langPop}
    </div>`;

  const lib = details.library;
  const library = lib == null ? `<div class="d-item d-empty">Loading…</div>`
    : lib.length ? `<div class="d-card">${lib.map((f) => `<a class="d-item d-link" href="/api/bots/${b.id}/library/${encodeURIComponent(f.name)}" target="_blank" rel="noopener">
        <span class="d-text"><span>${esc(f.name)}</span><span class="d-sub">${(f.size / 1024).toFixed(1)} KB · ${rowTime(f.modifiedAt)}</span></span>${ICONS.chevron}</a>`).join("")}</div>`
    : `<div class="d-lib-empty">Pages, files, and apps this Bot makes show up here.</div>`;

  const editor = details.avatarOpen ? `<div class="d-editor">
      <div class="d-tabs small">
        <button data-atab="bot" class="${details.avatarTab === "bot" ? "on" : ""}">Bot</button>
        <button data-atab="generate" class="${details.avatarTab === "generate" ? "on" : ""}">Generate</button>
        <button data-atab="upload" class="${details.avatarTab === "upload" ? "on" : ""}">Upload</button>
      </div>
      ${details.avatarTab === "bot" ? `
        <div class="d-ed-label">Shape</div>
        <div class="d-ed-grid">${Object.keys(SHAPES).map((s) => `<button data-eshape="${s}" class="${b.shape === s ? "on" : ""}">${avatar(b.color, s, 44, false, b.expression)}</button>`).join("")}</div>
        <div class="d-ed-label">Expression</div>
        <div class="d-ed-grid">${Object.keys(EXPRESSIONS).map((e) => `<button data-eexpr="${e}" class="${b.expression === e ? "on" : ""}" title="${e}">${avatar(b.color, b.shape, 40, false, e)}</button>`).join("")}</div>
        <div class="d-ed-label">Colour</div>
        <div class="d-ed-colors">${COLORS.map((c) => `<button data-ecolor="${c}" class="${b.color === c ? "on" : ""}" style="background:${c}"></button>`).join("")}</div>
        ${b.avatarImage ? `<button class="d-ed-remove" id="d-avatar-remove">Remove photo</button>` : ""}`
      : details.avatarTab === "generate" ? `
        <textarea class="q-other" id="d-gen-text" rows="3" placeholder="Describe your avatar…"></textarea>
        <div class="q-foot"><button class="q-btn" id="d-gen-go">Generate</button></div>
        <div class="d-sub">Asks ${esc(b.name)} to design and save it.</div>`
      : `
        <label class="d-drop">Drag, drop, or paste an image — or browse
          <input type="file" id="d-upload" accept="image/*" hidden></label>
        ${b.avatarImage ? `<button class="d-ed-remove" id="d-avatar-remove">Remove photo</button>` : ""}`}
    </div>` : "";

  const appAccess = `
    <div class="d-section"><span>App access</span></div>
    <div class="d-sub" style="padding:0 4px 8px">${esc(b.name)} can use only the apps that are on <b>and</b> connected${b.harness === "claude" ? "" : " — and only while it runs on a Claude model"}.</div>
    <div class="d-card">${(ALL_APPS.length ? ALL_APPS : APPS.map((a) => a.name)).map((a) => `<div class="d-item"><span class="d-text">${esc(a)}${isConnected(a) ? "" : `<div class="d-sub">Not connected</div>`}</span>${toggle((b.apps || []).includes(a), `data-app="${esc(a)}"`)}</div>`).join("")}</div>`;
  const settings = `
    <div class="d-section"><span>Bot</span></div>
    <div class="d-card">
      <div class="d-item"><span class="d-text">Model<div class="d-sub">Change it in the picker under the chat</div></span><span class="d-val">${esc(b.model ? (b.harness === "pi" ? b.model.split("/").slice(1).join("/") : b.model) : "Default")} · ${esc(ENGINE[b.harness] || b.harness)}</span></div>
      <div class="d-item"><span class="d-text">Hide from sidebar</span>${toggle(b.hidden, 'id="d-hide"')}</div>
    </div>
    ${appAccess}
    ${b.primary ? "" : `<div class="d-card"><button class="d-item d-link d-danger" id="d-delete">${ICONS.trash}<span>Delete Bot</span></button></div>`}`;
  el.innerHTML = `
    <button class="d-close" id="d-close" title="Close"><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18"/></svg></button>
    <div class="d-hero"><button class="d-avatar-btn" id="d-avatar" title="Change avatar">${avatarFor(b, 120)}</button>
      <input class="d-name" id="d-name" value="${esc(b.name)}" maxlength="60" title="Rename" spellcheck="false" /></div>
    ${editor}
    <div class="d-tabs">
      <button data-tab="activity" class="${details.tab === "activity" ? "on" : ""}">Activity</button>
      <button data-tab="library" class="${details.tab === "library" ? "on" : ""}">Library</button>
      <button data-tab="settings" class="${details.tab === "settings" ? "on" : ""}">Settings</button>
    </div>
    ${details.tab === "activity" ? activity : details.tab === "library" ? library : settings}`;
}

async function patchBot(body) {
  try { upsertBot(await api("PATCH", `/api/bots/${activeId}`, body)); render(true); renderDetails(); }
  catch (err) { alert(err.message); }
}

$("bot-pill").addEventListener("click", () => { if (!activeGroupId) details.open ? closeDetails() : openDetails(); });
function speak(text, b) {
  try {
    const v = voiceOf(b);
    if (!v.name || !text || !document.hasFocus()) return;
    speechSynthesis.cancel();
    const u = new SpeechSynthesisUtterance(text.replace(/[#*_`>\[\]()]/g, "").slice(0, 400));
    u.rate = v.speed;
    speechSynthesis.speak(u);
  } catch {}
}
function previewVoice(name) {
  try {
    speechSynthesis.cancel();
    const u = new SpeechSynthesisUtterance(`Hi, I'm ${name}.`);
    u.rate = voiceOf(bot(activeId)).speed;
    speechSynthesis.speak(u);
  } catch {}
}

$("details").addEventListener("click", async (e) => {
  const play = e.target.closest("[data-play]");
  if (play) { e.stopPropagation(); return previewVoice(play.dataset.play); }
  const t = e.target.closest("button");
  if (!t) return;
  if (t.id === "d-close") return closeDetails();
  if (t.dataset.tab) { details.tab = t.dataset.tab; return renderDetails(); }
  if (t.dataset.atab) { details.avatarTab = t.dataset.atab; return renderDetails(); }
  if (t.id === "d-avatar") { details.avatarOpen = !details.avatarOpen; return renderDetails(); }
  if (t.dataset.eshape) return patchBot({ shape: t.dataset.eshape });
  if (t.dataset.eexpr) return patchBot({ expression: t.dataset.eexpr });
  if (t.dataset.ecolor) return patchBot({ color: t.dataset.ecolor });
  if (t.id === "d-avatar-remove") return patchBot({ avatarImage: "" });
  if (t.id === "d-gen-go") {
    const desc = $("d-gen-text")?.value.trim();
    if (!desc) return;
    details.avatarOpen = false;
    closeDetails();
    return sendText(`Design yourself a new avatar: ${desc}. Save it as avatar.png in your bot folder.`);
  }
  if (t.id === "d-computer") return openScreen();
  if (t.id === "d-voice") { details.voiceOpen = !details.voiceOpen; details.langOpen = false; return renderDetails(); }
  if (t.id === "d-lang") { details.langOpen = !details.langOpen; details.voiceOpen = false; return renderDetails(); }
  if (t.dataset.voice) {
    const v = voiceOf(bot(activeId));
    return patchBot({ voice: `${t.dataset.voice}|${v.speed}` });
  }
  if (t.id === "d-voice-on") {
    const v = voiceOf(bot(activeId));
    return patchBot({ voice: v.name ? "" : `Liora|${v.speed}` });
  }
  if (t.dataset.lang !== undefined) { details.langOpen = false; return patchBot({ language: t.dataset.lang }); }
  if (t.dataset.prefill) { $("input").value = t.dataset.prefill; $("input").focus(); return; }
  if (t.dataset.app) {
    const set = new Set(bot(activeId).apps || []);
    set.has(t.dataset.app) ? set.delete(t.dataset.app) : set.add(t.dataset.app);
    return patchBot({ apps: [...set] });
  }
  if (t.id === "d-hide") return patchBot({ hidden: !bot(activeId).hidden });
  if (t.dataset.routine) {
    const r = details.routines.find((x) => x.id === t.dataset.routine);
    try { Object.assign(r, await api("PATCH", `/api/routines/${r.id}`, { enabled: !r.enabled })); } catch (err) { alert(err.message); }
    return renderDetails();
  }
  if (t.id === "d-delete") {
    const b = bot(activeId);
    if (confirm(`Delete ${b.name}? This erases its chat, memory, and routines. Files on the computer stay.`)) {
      try { await api("DELETE", `/api/bots/${b.id}`); closeDetails(); } catch (err) { alert(err.message); }
    }
  }
});
$("details").addEventListener("change", (e) => {
  if (e.target.id === "d-upload" && e.target.files?.[0]) {
    const r = new FileReader();
    r.onload = () => patchBot({ avatarImage: r.result });
    r.readAsDataURL(e.target.files[0]);
  }
});
$("details").addEventListener("input", (e) => {
  if (e.target.id === "d-speed") {
    $("d-speed-val").textContent = `${e.target.value}x`;
    const v = voiceOf(bot(activeId));
    if (v.name) patchBot({ voice: `${v.name}|${e.target.value}` });
  }
  if (e.target.id === "d-lang-q") { details.langFilter = e.target.value; const pos = e.target.selectionStart; renderDetails(); const q = $("d-lang-q"); q.focus(); q.setSelectionRange(pos, pos); }
});
$("details").addEventListener("keydown", (e) => { if (e.target.id === "d-name" && e.key === "Enter") e.target.blur(); });
$("details").addEventListener("focusout", (e) => {
  if (e.target.id !== "d-name") return;
  const name = e.target.value.trim();
  if (name && name !== bot(activeId)?.name) patchBot({ name });
  else e.target.value = bot(activeId)?.name ?? "";
});
document.addEventListener("keydown", (e) => { if (e.key === "Escape" && details.open && $("nb").hidden) closeDetails(); });

$("hidden-btn").addEventListener("click", () => { showHidden = !showHidden; renderSidebar(); });
$("search-btn").addEventListener("click", () => openPalette());
$("search").addEventListener("input", (e) => { filter = e.target.value; renderSidebar(); });
$("messages").addEventListener("scroll", updateScrollBtn);
$("scroll-down").addEventListener("click", () => $("messages").scrollTo({ top: $("messages").scrollHeight, behavior: "smooth" }));
window.addEventListener("focus", () => { markRead(); renderSidebar(); });

load().then(connect).catch((err) => { $("messages").innerHTML = `<div class="timestamp">Can't reach the server: ${esc(err.message)}</div>`; });

// ---------- Overlays: palette, account, settings, apps, templates ----------

async function saveSetting(key, value) {
  appSettings[key] = value;
  try { await api("PATCH", "/api/settings", { key, value }); } catch (err) { alert(err.message); }
}

// Command palette
function openPalette() {
  $("palette").hidden = false;
  $("palette-q").value = "";
  renderPalette("");
  $("palette-q").focus();
}
function closePalette() { $("palette").hidden = true; }
function renderPalette(q) {
  const query = q.trim().toLowerCase();
  const actions = [
    { label: "New Bot", run: () => { closePalette(); openNewBot(); } },
    { label: "New group chat", run: () => { closePalette(); openGroupModal(); } },
    { label: "Apps", run: () => { closePalette(); openApps(); } },
    { label: "Bot Templates", run: () => { closePalette(); openTemplates(); } },
    { label: "Keyboard shortcuts", run: () => { closePalette(); $("shortcuts").hidden = false; } },
    { label: "Settings", run: () => { closePalette(); openSettings("general"); } },
  ].filter((a) => !query || a.label.toLowerCase().includes(query));
  const found = bots.filter((b) => !query || b.name.toLowerCase().includes(query) || (b.preview || "").toLowerCase().includes(query));
  $("palette-list").innerHTML = `
    ${found.length ? `<div class="pal-head">${query ? "Bots & chats" : "Recent Bots & chats"}</div>` +
      found.map((b) => `<button class="pal-row" data-open-bot="${b.id}">${avatarFor(b, 36)}<span class="pal-text"><b>${esc(b.name)}</b><i>${esc(b.preview || "")}</i></span></button>`).join("") : ""}
    ${actions.length ? `<div class="pal-head">Actions</div>` +
      actions.map((a, i) => `<button class="pal-row" data-action="${i}"><span class="pal-text"><b>${a.label}</b></span></button>`).join("") : ""}
    ${!found.length && !actions.length ? `<div class="pal-empty">Nothing matches.</div>` : ""}`;
  $("palette-list").querySelectorAll("[data-open-bot]").forEach((el) => el.addEventListener("click", () => { closePalette(); open(el.dataset.openBot); }));
  $("palette-list").querySelectorAll("[data-action]").forEach((el) => el.addEventListener("click", () => actions[+el.dataset.action].run()));
}
$("palette-q").addEventListener("input", (e) => renderPalette(e.target.value));
$("palette-q").addEventListener("keydown", (e) => {
  if (e.key === "Enter") { const first = $("palette-list").querySelector(".pal-row"); if (first) first.click(); }
});
$("palette").addEventListener("mousedown", (e) => { if (e.target === $("palette")) closePalette(); });
document.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); $("palette").hidden ? openPalette() : closePalette(); }
  if (e.key === "Escape") { closePalette(); $("account-menu").hidden = true; $("shortcuts").hidden = true; }
});

// Account menu: opens upward from your name at the bottom of the sidebar.
// "Install app" uses Chrome's install prompt when the browser offers it.
let installPrompt = null;
window.addEventListener("beforeinstallprompt", (e) => { e.preventDefault(); installPrompt = e; });
window.addEventListener("appinstalled", () => { installPrompt = null; });
function renderAccountMenu() {
  const installed = matchMedia("(display-mode: standalone)").matches;
  const items = [
    ["settings", "Settings"], ["usage", "Usage"], ["apps", "Apps"], ["templates", "Bot Templates"],
    ["shortcuts", "Keyboard shortcuts"], ...(installed ? [] : [["install", "Install app"]]),
  ];
  $("account-menu").innerHTML = `<div class="am-head"><b>${esc(me.name || "You")}</b><span>${bots.length} Bot${bots.length === 1 ? "" : "s"} · self-hosted</span></div>` +
    items.map(([k, l]) => `<button type="button" data-am="${k}">${l}</button>`).join("");
}
$("me-btn").addEventListener("click", (e) => {
  e.stopPropagation();
  const m = $("account-menu");
  if (!m.hidden) { m.hidden = true; return; }
  renderAccountMenu();
  m.hidden = false;
});
document.addEventListener("click", (e) => { if (!$("account-menu").hidden && !$("account-menu").contains(e.target)) $("account-menu").hidden = true; });
$("account-menu").addEventListener("click", async (e) => {
  const k = e.target.closest("[data-am]")?.dataset.am;
  if (!k) return;
  $("account-menu").hidden = true;
  if (k === "settings") openSettings("general");
  else if (k === "usage") openSettings("usage");
  else if (k === "apps") openApps();
  else if (k === "templates") openTemplates();
  else if (k === "shortcuts") $("shortcuts").hidden = false;
  else if (k === "install") {
    if (installPrompt) { installPrompt.prompt(); await installPrompt.userChoice; installPrompt = null; }
    else alert("To install: open this page in Chrome, tap ⋮ (three dots), then \"Install app\" or \"Add to Home screen\". On iPhone Safari: Share → Add to Home Screen.");
  }
});

// The user's apps. Only those his Claude account really connects (claude.ai →
// Settings → Connectors) show as Connected; per-Bot access is switched on in each
// Bot's panel (Settings → App access).
const isConnected = (n) => CONNECTED.some((c) => c.toLowerCase() === n.toLowerCase());
const APPS = [
  { name: "Gmail", cat: "Communication", color: "#e5484d", line: "Read, search and send email" },
  { name: "Google Calendar", cat: "Productivity", color: "#2f7df6", line: "See and schedule events" },
  { name: "Google Drive", cat: "Productivity", color: "#f5a623", line: "Find and share files" },
  { name: "Google Docs", cat: "Productivity", color: "#2f7df6", line: "Read and edit documents" },
  { name: "Google Contacts", cat: "Productivity", color: "#21c193", line: "People and contact details" },
  { name: "Google Tasks", cat: "Productivity", color: "#e68719", line: "Task lists and due dates" },
  { name: "Google Forms", cat: "Productivity", color: "#7e3ff2", line: "Forms and responses" },
  { name: "Notion", cat: "Productivity", color: "#ececf0", line: "Read and update pages" },
  { name: "Canva", cat: "Design", color: "#12b5a5", line: "Designs, posts and exports" },
  { name: "Zoom", cat: "Communication", color: "#2f7df6", line: "Meetings and recordings" },
  { name: "Dropbox", cat: "Productivity", color: "#1665c1", line: "Files and sharing" },
  { name: "Spotify", cat: "Media", color: "#21d165", line: "Music and playlists" },
  { name: "Facebook", cat: "Social", color: "#1e7bf2", line: "Pages, posts and comments" },
  { name: "Instagram", cat: "Social", color: "#e61388", line: "Posts, reels and comments" },
  { name: "Messenger", cat: "Communication", color: "#7e3ff2", line: "Chats and Marketplace threads" },
  { name: "Threads", cat: "Social", color: "#6a6a6a", line: "Posts and replies" },
  { name: "GitHub", cat: "Development", color: "#7d7d7d", line: "Issues, pull requests, repos" },
  { name: "vidIQ", cat: "Media", color: "#e61336", line: "YouTube research and analytics" },
  { name: "Meta Business Manager", cat: "Social", color: "#1665c1", line: "Ads, Pages and insights" },
];
let appsFilter = { q: "", cat: "All" };

function openApps() { $("apps").hidden = false; renderApps(); }
function renderApps() {
  const base = ALL_APPS.length ? ALL_APPS : APPS.map((a) => a.name);
  // Connected first, including connectors that aren't in the list (e.g. Gamma).
  const names = [...new Set([...CONNECTED, ...base])].sort((a, b) => isConnected(b) - isConnected(a));
  const meta = (n) => APPS.find((a) => a.name === n) || { cat: "More", color: "#444", line: "" };
  const cats = ["All", ...new Set(names.map((n) => meta(n).cat))];
  const list = names.filter((n) => (appsFilter.cat === "All" || meta(n).cat === appsFilter.cat) &&
    (!appsFilter.q || n.toLowerCase().includes(appsFilter.q.toLowerCase())));
  $("apps-body").innerHTML = `
    <div class="apps-head">
      <span class="apps-stack">${names.slice(0, 5).map((n) => `<span class="app-tile small" style="background:${meta(n).color}">${esc(n[0])}</span>`).join("")}</span>
      <b>${names.filter(isConnected).length} connected</b>
      <button class="apps-templates" id="apps-templates">Bot templates →</button>
    </div>
    <input class="palette-input apps-search" id="apps-q" placeholder="Search your apps" value="${esc(appsFilter.q)}">
    <div class="chips">${cats.map((c) => `<button class="chip ${appsFilter.cat === c ? "on" : ""}" data-cat="${c}">${c}</button>`).join("")}</div>
    <div class="apps-grid" style="margin-top:12px">${list.map((n) => `<div class="app-card">
        <span class="app-tile" style="background:${meta(n).color}">${esc(n[0])}</span>
        <span class="app-meta"><b>${n}</b><i>${esc(meta(n).line)}</i></span>
        <span class="app-on">${isConnected(n) ? "Connected" : "Not connected"}</span>
      </div>`).join("") || `<div class="pal-empty">No apps match.</div>`}</div>
    <div class="d-section"><span>This device</span></div>
    <div class="apps-grid">
      ${[["Browser", "Open sites, fill forms, take screenshots"], ["Files", "Read and write files on this computer"], ["Terminal", "Run commands and scripts"]].map(([n, l]) =>
        `<div class="app-card"><span class="app-tile" style="background:#3a3a3a">${n[0]}</span><span class="app-meta"><b>${n}</b><i>${l}</i></span><span class="app-on">Available</span></div>`).join("")}
    </div>
    <p class="apps-note">Apps connect through your Claude account: on claude.ai open Settings → Connectors and connect the app; it shows as Connected here within 10 minutes. Connected apps work for Bots running on a Claude model, and each Bot can use only the apps you switch on for it (its panel → Settings → App access).</p>`;
  $("apps-q").addEventListener("input", (e) => { appsFilter.q = e.target.value; const pos = e.target.selectionStart; renderApps(); const q = $("apps-q"); q.focus(); q.setSelectionRange(pos, pos); });
  $("apps-body").querySelectorAll("[data-cat]").forEach((el) => el.addEventListener("click", () => { appsFilter.cat = el.dataset.cat; renderApps(); }));
  $("apps-templates").addEventListener("click", () => { $("apps").hidden = true; openTemplates(); });
}
$("apps-btn").addEventListener("click", openApps);
$("apps-close").addEventListener("click", () => { $("apps").hidden = true; });

// New group chat
const ng = { picked: new Set(), q: "" };
function openGroupModal() {
  ng.picked = new Set();
  ng.q = "";
  $("ng-to").value = "";
  $("ng-name").value = "";
  $("group-modal").hidden = false;
  renderGroupPicker();
  $("ng-to").focus();
}
function renderGroupPicker() {
  $("ng-chips").innerHTML = [...ng.picked].map((id) => {
    const b = bot(id);
    return b ? `<button type="button" class="ng-chip" data-unpick="${id}">${avatarFor(b, 22)}<span>${esc(b.name)}</span><span>✕</span></button>` : "";
  }).join("");
  const q = ng.q.toLowerCase();
  $("ng-list").innerHTML = bots.filter((b) => !ng.picked.has(b.id) && (!q || b.name.toLowerCase().includes(q)))
    .map((b) => `<button type="button" class="ng-row" data-pick="${b.id}">${avatarFor(b, 36)}<span>${esc(b.name)}</span></button>`).join("")
    || '<div class="pal-empty">No Bots left to add.</div>';
  $("ng-create").disabled = ng.picked.size < 2;
}
$("ng-to").addEventListener("input", (e) => { ng.q = e.target.value; renderGroupPicker(); });
$("ng-list").addEventListener("click", (e) => { const r = e.target.closest("[data-pick]"); if (r) { ng.picked.add(r.dataset.pick); renderGroupPicker(); } });
$("ng-chips").addEventListener("click", (e) => { const r = e.target.closest("[data-unpick]"); if (r) { ng.picked.delete(r.dataset.unpick); renderGroupPicker(); } });
$("ng-cancel").addEventListener("click", () => { $("group-modal").hidden = true; });
$("ng-close").addEventListener("click", () => { $("group-modal").hidden = true; });
$("group-modal").addEventListener("mousedown", (e) => { if (e.target === $("group-modal")) $("group-modal").hidden = true; });
$("ng-create").addEventListener("click", async () => {
  try {
    const g = await api("POST", "/api/groups", { name: $("ng-name").value.trim(), botIds: [...ng.picked] });
    upsertGroup(g);
    $("group-modal").hidden = true;
    openGroup(g.id);
  } catch (err) { alert(err.message); }
});
$("apps").addEventListener("mousedown", (e) => { if (e.target === $("apps")) $("apps").hidden = true; });

// Explainer modal (shared)
let explainerOk = null;
function openExplainer({ title, body, ok, onOk }) {
  explainerOk = onOk || null;
  $("explainer-body").innerHTML = `<h3 class="ex-title">${esc(title)}</h3>${body}
    <div class="q-foot"><button class="nb-btn" id="ex-cancel">Cancel</button><button class="q-btn" id="ex-ok">${esc(ok || "Continue")}</button></div>`;
  $("explainer").hidden = false;
  $("ex-cancel").addEventListener("click", () => { $("explainer").hidden = true; });
  $("ex-ok").addEventListener("click", async () => { $("explainer").hidden = true; if (explainerOk) await explainerOk(); });
}
$("explainer").addEventListener("mousedown", (e) => { if (e.target === $("explainer")) $("explainer").hidden = true; });

// Bot templates
const TEMPLATES = [
  { name: "Research Scout", by: "SuperBot team", cat: "Personal", color: "#1e7bf2", shape: "circle", expression: "curious",
    desc: "Watches topics you care about and brings back short, sourced briefings.",
    instructions: "You are a research scout. Track the topics the user gives you. For each briefing: search several sources, cross-check claims, and report in short plain English with source names and dates. Never present an unverified claim as fact." },
  { name: "Inbox Zero Helper", by: "SuperBot team", cat: "Productivity", color: "#e5484d", shape: "squircle", expression: "attentive",
    desc: "Sorts email into what needs a reply, what can wait, and what to ignore.",
    instructions: "You manage the user's inbox. Each morning, sort new mail into: reply today, can wait, ignore. Draft replies for the first group but never send without approval. Keep summaries to one line per email." },
  { name: "Deal Hunter", by: "SuperBot team", cat: "Personal", color: "#21d165", shape: "pebble", expression: "excited",
    desc: "Watches prices on products you name and pings you when they drop.",
    instructions: "You watch prices. The user names products and target prices; you check them on the schedule they set and report only real drops with the store name and the delivered total. Never buy anything without explicit approval." },
  { name: "Social Poster", by: "SuperBot team", cat: "Marketing", color: "#e61388", shape: "capsule", expression: "happy",
    desc: "Drafts posts in your voice and queues them for your pages.",
    instructions: "You draft social posts in the user's voice from their notes. Prepare drafts ahead of each slot, keep them compact, and never publish anything with a number, news claim, or named company until it is checked against a live source." },
  { name: "Meeting Scribe", by: "SuperBot team", cat: "Productivity", color: "#7e3ff2", shape: "hexagon", expression: "neutral",
    desc: "Turns meeting notes into decisions, owners, and follow-ups.",
    instructions: "You turn meeting notes and transcripts into: decisions made, action items with owners, and open questions. Keep it short. Ask when an owner or deadline is unclear instead of guessing." },
  { name: "Code Reviewer", by: "SuperBot team", cat: "Engineering", color: "#171717", shape: "triangle", expression: "suspicious",
    desc: "Reviews diffs for bugs, risks, and missing tests before you merge.",
    instructions: "You review code changes. Look for correctness bugs, security risks, and missing tests, in that order. Report findings with file and line, most severe first. Do not rewrite code unless asked." },
];
let tplFilter = { q: "", cat: "All" };

function openTemplates() { $("templates").hidden = false; renderTemplates(); }
function renderTemplates() {
  const cats = ["All", ...new Set(TEMPLATES.map((t) => t.cat))];
  const list = TEMPLATES.filter((t) => (tplFilter.cat === "All" || t.cat === tplFilter.cat) &&
    (!tplFilter.q || t.name.toLowerCase().includes(tplFilter.q.toLowerCase()) || t.by.toLowerCase().includes(tplFilter.q.toLowerCase())));
  $("templates-body").innerHTML = `
    <input class="palette-input apps-search" id="tpl-q" placeholder="Search by creator or bot name" value="${esc(tplFilter.q)}">
    <div class="chips">${cats.map((c) => `<button class="chip ${tplFilter.cat === c ? "on" : ""}" data-tcat="${c}">${c}</button>`).join("")}</div>
    <div class="d-section"><span>Featured</span></div>
    <div class="tpl-grid">${list.slice(0, 3).map((t) => `<button class="tpl-card" data-tpl="${t.name}">
        ${avatar(t.color, t.shape, 54, false, t.expression)}<b>${t.name}</b><i>by ${t.by}</i><span>${t.desc}</span></button>`).join("")}</div>
    <div class="d-section"><span>From the team</span></div>
    ${list.map((t) => `<div class="tpl-row"><span class="tpl-row-text"><b>${t.name}</b><i>${t.desc}</i></span>
      <button class="app-btn" data-add="${t.name}">Add</button></div>`).join("") || `<div class="pal-empty">No templates match.</div>`}`;
  $("tpl-q").addEventListener("input", (e) => { tplFilter.q = e.target.value; const pos = e.target.selectionStart; renderTemplates(); const q = $("tpl-q"); q.focus(); q.setSelectionRange(pos, pos); });
  $("templates-body").querySelectorAll("[data-tcat]").forEach((el) => el.addEventListener("click", () => { tplFilter.cat = el.dataset.tcat; renderTemplates(); }));
  $("templates-body").querySelectorAll("[data-tpl]").forEach((el) => el.addEventListener("click", () => openTemplateDetail(el.dataset.tpl)));
  $("templates-body").querySelectorAll("[data-add]").forEach((el) => el.addEventListener("click", () => addTemplate(el.dataset.add)));
}
function openTemplateDetail(name) {
  const t = TEMPLATES.find((x) => x.name === name);
  if (!t) return;
  $("template-detail-body").innerHTML = `
    <div class="ex-pair">${avatar(t.color, t.shape, 64, false, t.expression)}</div>
    <h3 class="ex-title">${esc(t.name)}</h3>
    <p class="ex-sub">${esc(t.desc)}</p>
    <details class="tpl-context"><summary>Context</summary><p>${esc(t.instructions)}</p></details>
    <p class="ex-note">Last updated · by ${esc(t.by)}</p>
    <div class="q-foot"><button class="nb-btn" id="td-cancel">Cancel</button><button class="q-btn" id="td-add">Add Bot</button></div>`;
  $("template-detail").hidden = false;
  $("td-cancel").addEventListener("click", () => { $("template-detail").hidden = true; });
  $("td-add").addEventListener("click", () => { $("template-detail").hidden = true; addTemplate(name); });
}
$("template-detail").addEventListener("mousedown", (e) => { if (e.target === $("template-detail")) $("template-detail").hidden = true; });
async function addTemplate(name) {
  const t = TEMPLATES.find((x) => x.name === name);
  if (!t) return;
  try {
    const b = await api("POST", "/api/bots", { name: t.name, color: t.color, shape: t.shape, expression: t.expression, harness: defaultHarness, instructions: t.instructions });
    upsertBot(b);
    $("templates").hidden = true;
    open(b.id);
  } catch (err) { alert(err.message); }
}
$("templates-close").addEventListener("click", () => { $("templates").hidden = true; });
$("templates").addEventListener("mousedown", (e) => { if (e.target === $("templates")) $("templates").hidden = true; });

// Settings shell
let settingsTab = "general";
let vaultItems = null;
let vaultFilter = "all";
let vaultQuery = "";
const PERMS = [
  ["sendMessages", "Ask before sending messages or email"],
  ["publish", "Ask before publishing or posting"],
  ["delete", "Ask before deleting anything"],
  ["pay", "Ask before paying or buying"],
];

function openSettings(tab) {
  settingsTab = tab || "general";
  $("settings").hidden = false;
  vaultItems = null;
  renderSettings();
}
function renderSettings() {
  const nav = [["general", "General"], ["computer", "Computer"], ["permissions", "Permissions"], ["vault", "Vault"], ["usage", "Usage & Billing"], ["updates", "Updates"]];
  $("settings-nav").innerHTML = nav.map(([k, l]) => `<button data-snav="${k}" class="${settingsTab === k ? "on" : ""}">${l}</button>`).join("");
  $("settings-nav").querySelectorAll("[data-snav]").forEach((el) => el.addEventListener("click", () => { settingsTab = el.dataset.snav; renderSettings(); }));
  const body = $("settings-body");
  if (settingsTab === "general") {
    body.innerHTML = `<h3>General</h3>
      <label class="set-row"><span>Your name</span><input id="set-name" value="${esc(me.name)}"></label>
      <div class="q-foot"><button class="q-btn" id="set-name-save">Save</button></div>
      <label class="set-row"><span>Appearance</span><select id="set-theme">
        ${[["auto", "Automatic (dark on computer, light on phone)"], ["dark", "Dark"], ["light", "Light"]].map(([v, l]) =>
          `<option value="${v}" ${(localStorage.getItem("theme") || "auto") === v ? "selected" : ""}>${l}</option>`).join("")}
      </select></label>
      <p class="ex-note">Your Bots work on this computer, under your accounts. Everything they store stays here.</p>`;
    $("set-name-save").addEventListener("click", async () => { await saveSetting("me_name", $("set-name").value.trim() || me.name); load(true); });
    $("set-theme").addEventListener("change", (e) => {
      localStorage.setItem("theme", e.target.value);
      applyTheme();
      render(true); // Bot colours are re-checked against the new background
    });
  } else if (settingsTab === "computer") {
    body.innerHTML = `<h3>Computer</h3>
      <p>Each Bot has its own screen with a browser. Screens are <b>off</b> on this server right now — the Bots still have a browser, files, and a terminal for their work.</p>
      <p class="ex-note">Turning screens on needs Xvfb, openbox, and the voxl streamer installed on the server.</p>`;
  } else if (settingsTab === "permissions") {
    const p = appSettings.permissions || {};
    body.innerHTML = `<h3>Permissions</h3>` + PERMS.map(([k, l]) =>
      `<div class="set-row"><span>${l}</span><button type="button" class="switch ${p[k] ? "on" : ""}" data-perm="${k}"><span></span></button></div>`).join("") +
      `<p class="ex-note">Your Bots read these before every run.</p>`;
    body.querySelectorAll("[data-perm]").forEach((el) => el.addEventListener("click", async () => {
      const p2 = { ...(appSettings.permissions || {}) };
      p2[el.dataset.perm] = !p2[el.dataset.perm];
      await saveSetting("permissions", p2);
      renderSettings();
    }));
  } else if (settingsTab === "vault") {
    renderVault(body);
  } else if (settingsTab === "usage") {
    body.innerHTML = `<h3>Usage & Billing</h3><p>Loading…</p>`;
    api("GET", "/api/stats").then((s) => {
      body.innerHTML = `<h3>Usage & Billing</h3>
        <div class="set-row"><span>Bots</span><b>${s.bots}</b></div>
        <div class="set-row"><span>Messages</span><b>${s.messages}</b></div>
        <div class="set-row"><span>Routines</span><b>${s.routines}</b></div>
        <div class="set-row"><span>Vault items</span><b>${s.vaultItems}</b></div>
        <p class="ex-note">Self-hosted: no subscription. Your Bots run on the agent accounts signed in on this computer.</p>`;
    }).catch(() => { body.innerHTML = `<h3>Usage & Billing</h3><p>Couldn't load usage.</p>`; });
  } else {
    body.innerHTML = `<h3>Updates</h3>
      <p>You're running a local, self-hosted build of SuperBot.</p>
      <p class="ex-note">New versions come from the project repo; updating is a git pull and a rebuild on this computer.</p>`;
  }
}
$("settings-close").addEventListener("click", () => { $("settings").hidden = true; });
$("settings").addEventListener("mousedown", (e) => { if (e.target === $("settings")) $("settings").hidden = true; });

// Vault (inside Settings)
const VAULT_TYPES = { login: "Logins", card: "Payments", contact: "Contacts" };
async function renderVault(body) {
  if (!vaultItems) {
    body.innerHTML = `<h3>Vault</h3><p>Loading…</p>`;
    vaultItems = await api("GET", "/api/vault").catch(() => []);
    if (settingsTab !== "vault" || $("settings").hidden) return;
  }
  const counts = { all: vaultItems.length, login: 0, card: 0, contact: 0 };
  for (const i of vaultItems) counts[i.type]++;
  const list = vaultItems.filter((i) => (vaultFilter === "all" || i.type === vaultFilter) &&
    (!vaultQuery || i.title.toLowerCase().includes(vaultQuery) || (i.subtitle || "").toLowerCase().includes(vaultQuery)));
  body.innerHTML = `<h3>Vault</h3>
    <div class="chips">${[["all", `All ${counts.all}`], ["login", `Logins ${counts.login}`], ["card", `Payments ${counts.card}`], ["contact", `More`]].map(([k, l]) =>
      `<button class="chip ${vaultFilter === k ? "on" : ""}" data-vfilter="${k}">${l}</button>`).join("")}
      <span class="vault-new"><button class="app-btn" id="vault-new-btn">New item ▾</button>
      <span class="vault-menu" id="vault-menu" hidden>
        <button data-vnew="login">Login</button><button data-vnew="card">Card</button>
        <button data-vnew="contact">Contact info</button><button data-vnew="import">Import</button>
      </span></span></div>
    <input class="palette-input apps-search" id="vault-q" placeholder="Search Vault" value="${esc(vaultQuery)}">
    <input type="file" id="vault-import" accept=".json" hidden>
    ${list.map((i) => `<button class="vault-row" data-vitem="${i.id}">
      <span class="app-tile" style="background:#3a3a3a">${i.type === "card" ? "▭" : i.type === "contact" ? "☰" : "⚿"}</span>
      <span class="pal-text"><b>${esc(i.title)}</b><i>${esc(i.subtitle || "")}</i></span>›</button>`).join("") || `<div class="pal-empty">No items yet.</div>`}
    <p class="ex-note">Stored encrypted on this computer. Your Bots use an entry only when its hints say to — they never see raw passwords in chat.</p>`;
  body.querySelectorAll("[data-vfilter]").forEach((el) => el.addEventListener("click", () => { vaultFilter = el.dataset.vfilter; renderVault(body); }));
  $("vault-q").addEventListener("input", (e) => { vaultQuery = e.target.value.toLowerCase(); const pos = e.target.selectionStart; renderVault(body); const q = $("vault-q"); q.focus(); q.setSelectionRange(pos, pos); });
  $("vault-new-btn").addEventListener("click", () => { $("vault-menu").hidden = !$("vault-menu").hidden; });
  body.querySelectorAll("[data-vnew]").forEach((el) => el.addEventListener("click", () => {
    if (el.dataset.vnew === "import") return $("vault-import").click();
    vaultForm(body, el.dataset.vnew, null);
  }));
  $("vault-import").addEventListener("change", async (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const items = JSON.parse(await file.text());
      for (const it of Array.isArray(items) ? items : [items]) {
        await api("POST", "/api/vault", { type: it.type || "login", title: it.title || "Imported", subtitle: it.subtitle || "", fields: it.fields || {}, hints: it.hints || "" });
      }
      vaultItems = null;
      renderVault(body);
    } catch (err) { alert(`Import failed: ${err.message}`); }
  });
  body.querySelectorAll("[data-vitem]").forEach((el) => el.addEventListener("click", () => {
    const item = vaultItems.find((i) => i.id === +el.dataset.vitem);
    if (item) vaultForm(body, item.type, item);
  }));
}
function vaultForm(body, type, item) {
  const f = item?.fields || {};
  const val = (k) => esc(f[k] || "");
  const fieldsHtml = {
    login: `
      <label class="set-row"><span>Website</span><input data-f="website" value="${val("website")}" placeholder="example.com"></label>
      <p class="ex-note">Fills on that site and its subdomains. <a href="#" id="v-add-site">+ Add website</a></p>
      <span id="v-site2"></span>
      <label class="set-row"><span>Username or email</span><input data-f="username" value="${val("username")}"></label>
      <label class="set-row"><span>Password</span><input data-f="password" type="password" value="${val("password")}"></label>`,
    card: `
      <label class="set-row"><span>Card number</span><input data-f="number" value="${val("number")}" inputmode="numeric"></label>
      <label class="set-row"><span>Expiry</span><input data-f="expiry" value="${val("expiry")}" placeholder="MM/YY"></label>
      <label class="set-row"><span>Security code</span><input data-f="cvc" value="${val("cvc")}" placeholder="CVC (optional)"></label>
      <label class="set-row"><span>Name on card</span><input data-f="name" value="${val("name")}"></label>
      <label class="set-row"><span>Nickname</span><input data-f="nickname" value="${val("nickname")}" placeholder="e.g. Travel"></label>
      <label class="set-row"><span>Billing address</span><input data-f="billing" value="${val("billing")}"></label>`,
    contact: `
      <label class="set-row"><span>Full name</span><input data-f="fullname" value="${val("fullname")}"></label>
      <label class="set-row"><span>Address</span><input data-f="address" value="${val("address")}"></label>
      <label class="set-row"><span>Address line 2</span><input data-f="address2" value="${val("address2")}"></label>
      <label class="set-row"><span>City</span><input data-f="city" value="${val("city")}"></label>
      <label class="set-row"><span>State or region</span><input data-f="state" value="${val("state")}"></label>
      <label class="set-row"><span>ZIP or postal code</span><input data-f="zip" value="${val("zip")}"></label>
      <label class="set-row"><span>Country</span><input data-f="country" value="${val("country")}"></label>
      <label class="set-row"><span>Phone</span><input data-f="phone" value="${val("phone")}"></label>
      <label class="set-row"><span>Email</span><input data-f="email" value="${val("email")}"></label>
      <label class="set-row"><span>Label</span><input data-f="label" value="${val("label")}" placeholder="e.g. Home"></label>`,
  }[type];
  body.innerHTML = `<h3>${item ? "Edit" : "New"} ${type === "login" ? "login" : type === "card" ? "card" : "contact info"}</h3>
    ${fieldsHtml}
    <label class="set-row"><span>Hints</span><input id="v-hints" value="${esc(item?.hints || "")}" placeholder="Tell the Bot when to use this entry"></label>
    ${type === "login" ? `<p class="ex-note">The Bot can use this login to sign in for you on the site above.</p>` : ""}
    ${type === "card" ? `<p class="ex-note">The card is checked as valid and active when saved.</p>` : ""}
    <div class="q-foot">
      ${item ? `<button class="nb-btn danger" id="v-delete">Delete</button>` : ""}
      <button class="nb-btn" id="v-cancel">Cancel</button>
      <button class="q-btn" id="v-save">${item ? "Save" : type === "login" ? "Save login" : type === "card" ? "Save card" : "Save contact info"}</button>
    </div>`;
  const site2 = body.querySelector("#v-add-site");
  if (site2) site2.addEventListener("click", (e) => {
    e.preventDefault();
    $("v-site2").innerHTML = `<label class="set-row"><span>Also fills on</span><input data-f="website2" value="${val("website2")}"></label>`;
  });
  $("v-cancel").addEventListener("click", () => renderVault(body));
  if (item) $("v-delete").addEventListener("click", async () => {
    await api("DELETE", `/api/vault/${item.id}`);
    vaultItems = null;
    renderVault(body);
  });
  $("v-save").addEventListener("click", async () => {
    const fields = {};
    body.querySelectorAll("[data-f]").forEach((el) => { if (el.value.trim()) fields[el.dataset.f] = el.value.trim(); });
    const title = type === "login" ? (fields.website || "Login") : type === "card" ? (fields.nickname || "Card") : (fields.fullname || "Contact");
    const subtitle = type === "login" ? (fields.username || "") : type === "card" ? (fields.number ? `•••• ${fields.number.replace(/\s/g, "").slice(-4)}` : "") : ([fields.city, fields.country].filter(Boolean).join(", "));
    try {
      if (item) await api("PATCH", `/api/vault/${item.id}`, { title, subtitle, fields, hints: $("v-hints").value });
      else await api("POST", "/api/vault", { type, title, subtitle, fields, hints: $("v-hints").value });
      vaultItems = null;
      renderVault(body);
    } catch (err) { alert(err.message); }
  });
}

// When "Automatic" flips between dark and light (window resized), re-check Bot colours.
matchMedia("(max-width: 760px)").addEventListener("change", () => render(true));
