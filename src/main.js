const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const DEFAULT_KEYWORDS = `聖霊=精霊,せいれい
御言葉=お言葉,みことば
アーメン=バーメン
御前=見舞い,見舞,みまえ
みもと=身元,御元
過越=杉越,杉越し,すぎこし
昇天=商店,しょうてん
福音=ふくいん
贖い=あがない
悔い改め=くいあらため
十字架=じゅうじか
インマヌエル
ハレルヤ`;
const SIZES = [40, 48, 56, 64, 76, 88, 104];

const $ = (id) => document.getElementById(id);
const setup = $("setup"), live = $("live"), caption = $("caption");
const status = $("status"), keywords = $("keywords"), startButton = $("start");
const downloadButton = $("download");
let size = Number(localStorage.getItem("size")) || 64;
document.documentElement.style.setProperty("--size", `${size}px`);
keywords.value = localStorage.getItem("keywords") ?? DEFAULT_KEYWORDS;

function showModel(state) {
  startButton.disabled = state !== "ready";
  downloadButton.hidden = state !== "missing";
  if (state === "ready") {
    status.textContent = "準備ができました。";
  } else if (state === "loading") {
    status.textContent = "モデルを読み込んでいます…";
  } else if (state === "missing") {
    status.textContent =
      "文字起こしに使うモデル（約 380 MB）がまだありません。インターネットの Hugging Face からダウンロードしてよければ、下のボタンを押してください。";
  } else if ("downloading" in state) {
    status.textContent = `モデルをダウンロードしています… ${state.downloading}%`;
  } else {
    status.textContent = `モデルを読み込めませんでした: ${state.failed}`;
  }
}

function showScreen(isLive) {
  setup.hidden = isLive;
  live.hidden = !isLive;
}

await listen("model", (e) => showModel(e.payload));
await listen("live", () => {
  caption.replaceChildren();
  showScreen(true);
});
await listen("ended", () => showScreen(false));
await listen("error", (e) => {
  status.textContent = e.payload;
  showScreen(false);
});
await listen("caption", ({ payload: { from, items } }) => {
  const follow = live.scrollTop + live.clientHeight >= live.scrollHeight - 8;
  items.forEach((text, i) => {
    const p = caption.children[from + i] ?? caption.appendChild(document.createElement("p"));
    p.textContent = text;
  });
  if (follow) live.scrollTop = live.scrollHeight;
});
showModel(await invoke("model_state"));

downloadButton.addEventListener("click", () => invoke("download_model"));

startButton.addEventListener("click", () => {
  localStorage.setItem("keywords", keywords.value);
  invoke("start", { keywords: keywords.value });
});

document.addEventListener("keydown", (e) => {
  if (live.hidden) return;
  if (e.key === "Escape") invoke("stop");
  const step = { "+": 1, ";": 1, "=": 1, "-": -1 }[e.key];
  if (!step) return;
  const i = SIZES.findIndex((s) => s >= size);
  size = SIZES[Math.max(0, Math.min(SIZES.length - 1, i + step))];
  localStorage.setItem("size", size);
  document.documentElement.style.setProperty("--size", `${size}px`);
});
