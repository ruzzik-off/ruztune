import "./globe.js";
const $ = (s) => document.querySelector(s);
const icon = (n) =>
  `<svg aria-hidden="true"><use href="icons.svg#${n}"/></svg>`;
document
  .querySelectorAll("[data-i]")
  .forEach((e) => (e.outerHTML = icon(e.dataset.i)));
$("#theme").innerHTML = icon("sun");
$("#theme").onclick = (e) => {
  e.currentTarget.innerHTML = icon(
    document.documentElement.classList.toggle("light") ? "moon" : "sun",
  );
};
$("#menu").onclick = () =>
  $("#menu").setAttribute("aria-expanded", $("nav").classList.toggle("open"));
$("nav").onclick = () => {
  $("nav").classList.remove("open");
  $("#menu").setAttribute("aria-expanded", false);
};
const services = [
  { name: "VK Музыка", logo: "assets/providers/vk.png" },
  { name: "Яндекс Музыка", logo: "assets/providers/yandex.png" },
  { name: "YouTube Music", logo: "assets/providers/youtube.png" },
  { name: "Spotify", logo: "assets/providers/spotify.png" },
  { name: "SoundCloud", logo: "assets/providers/soundcloud.png" },
];
const likes = new Set();
let selected = 0;
function refreshServices() {
  document.querySelectorAll(".service").forEach((row, i) => {
    row.firstElementChild.setAttribute("aria-pressed", i === selected);
    row.lastElementChild.setAttribute("aria-pressed", likes.has(i));
  });
}
services.forEach(({ name, logo }, i) => {
  const row = document.createElement("div");
  row.className = "service";
  row.innerHTML = `<button><img class="service-logo" src="${logo}" alt="" width="24" height="24" /><span>${name}</span>${icon("check")}</button><button aria-label="Нравится в ${name}">${icon("heart")}</button>`;
  row.firstElementChild.onclick = () => {
    selected = i;
    refreshServices();
  };
  row.lastElementChild.onclick = () => {
    const liked = likes.has(i);
    const synced = $("#sync").getAttribute("aria-checked") === "true";
    services.forEach((_, j) => {
      if (synced || i === j) liked ? likes.delete(j) : likes.add(j);
    });
    refreshServices();
  };
  $("#services").append(row);
});
refreshServices();
$("#sync").onclick = ({ currentTarget: button }) =>
  button.setAttribute(
    "aria-checked",
    button.getAttribute("aria-checked") !== "true",
  );

const platforms = [
  [
    "Windows",
    "windows",
    [".exe", ".msi", "-windows-x86_64-portable.zip"],
    "Запустите установщик EXE или MSI для Windows x64. Для запуска без установки распакуйте ZIP и откройте RuzTune.exe.",
  ],
  [
    "macOS",
    "apple",
    [".dmg", "-macos-universal.zip"],
    "Универсальная сборка для <strong>Apple Silicon (M1–M4)</strong> и <strong>Intel Mac</strong> (macOS 12+). Откройте DMG и перетащите RuzTune в «Программы».<br>Если при первом запуске macOS предупредит о неизвестном разработчике, выполните в Терминале <code>xattr -cr /Applications/RuzTune.app</code>.",
  ],
  [
    "Linux",
    "linux",
    [".AppImage", ".deb", ".tar.gz"],
    "Для x86_64. В папке загрузок выполните <code>chmod +x RuzTune*.AppImage && ./RuzTune*.AppImage</code>. Без FUSE 2 добавьте к запуску <code>--appimage-extract-and-run</code>.<br>Debian и Ubuntu — <code>sudo apt install ./RuzTune*.deb</code>. Для portable распакуйте архив и запустите <code>./RuzTune/run.sh</code>. Локальные данные приложения хранятся в папке <code>data</code>.",
  ],
  [
    "Android",
    "android",
    [".apk"],
    "Нужны Android 7.0 или новее, ARM64 и актуальный Android System WebView. Откройте APK на телефоне и при запросе разрешите установку из файлового менеджера.",
  ],
  [
    "iOS",
    "apple",
    [".ipa"],
    "iPhone с iOS 15 или новее. IPA не подписан. Сохраните его в «Файлы» без распаковки.<br><strong>AltStore Classic / SideStore</strong> — в настроенном приложении откройте My Apps → + и выберите IPA. Для AltStore нужен AltServer, для SideStore — локальный VPN.<br><strong>Sideloadly</strong> — подключите iPhone к ПК или Mac, перетащите IPA, введите Apple ID и нажмите Start.<br><strong>TrollStore</strong> — только на совместимых версиях iOS. Поделитесь IPA с TrollStore и нажмите Install.<br>С бесплатным Apple ID обновляйте подпись каждые 7 дней. Для подписи разработчика подтвердите доверие профилю, на iOS 16+ включите режим разработчика.",
  ],
];
const REPO = "ruzzik-off/ruztune";
const RELEASES_PAGE = `https://github.com/${REPO}/releases/latest`;

async function loadReleaseData() {
  try {
    const res = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (res.ok) {
      const rel = await res.json();
      if (Array.isArray(rel.assets) && rel.assets.length > 0) {
        return {
          tagName: rel.tag_name || "v0.2.7",
          url: rel.html_url || RELEASES_PAGE,
          assets: rel.assets.map((a) => ({
            name: a.name,
            size: a.size,
            url: a.browser_download_url,
          })),
        };
      }
    }
  } catch {}
  return fetch("release.json").then((r) => r.json());
}

const releaseData = await loadReleaseData();
const assets = releaseData.assets || [];
const footerLink = $("#releaseFooterLink");
if (footerLink && releaseData.tagName) {
  footerLink.href = releaseData.url || RELEASES_PAGE;
  footerLink.textContent = `Релиз ${releaseData.tagName} ↗`;
}
const featuresHeading = $("#features h2");
if (featuresHeading && releaseData.tagName) {
  featuresHeading.textContent = `Уже в ${releaseData.tagName}`;
}
const sourcesBadge = $("#sources strong");
if (sourcesBadge && releaseData.tagName) {
  sourcesBadge.textContent = `УЖЕ В ${String(releaseData.tagName).toUpperCase()}`;
}
const asset = (ext) => assets.find((a) => a.name.endsWith(ext));
const types = [
  "Установщик EXE",
  "Установщик MSI",
  "Portable ZIP",
  "Образ DMG · Universal",
  "Архив APP · Universal",
  "AppImage",
  "Debian / Ubuntu",
  "Portable TAR.GZ",
  "APK · ARM64",
  "IPA · без подписи",
];
const extensions = platforms.flatMap((p) => p[2]);
function select(id) {
  const [name, , exts, help] = platforms[id];
  document
    .querySelectorAll(".tabs button")
    .forEach((el, i) => el.setAttribute("aria-pressed", i === id));
  $("#unsigned").hidden = id !== 4;
  const first = asset(exts[0]);
  $("#quick").href = first ? first.url : RELEASES_PAGE;
  $("#quick").innerHTML = icon("download") + "Скачать для " + name;
  $("#builds").innerHTML =
    exts
      .map((ext) => {
        const a = asset(ext);
        if (!a) {
          return `<div class="file"><div>${types[extensions.indexOf(ext)]}<small>Собирается в релизе ${releaseData.tagName || "v0.2.7"}...</small></div><a class="primary" href="${RELEASES_PAGE}">${icon("download")}Релизы</a></div>`;
        }
        const sizeLabel = a.size ? ` · ${(a.size / 1e6).toFixed(1).replace(".", ",")} МБ` : "";
        return `<div class="file"><div>${types[extensions.indexOf(ext)]}${sizeLabel}<small>${a.name}</small></div><a class="primary" aria-label="Скачать ${a.name}" href="${a.url}">${icon("download")}Скачать</a></div>`;
      })
      .join("") +
    "<p>" +
    help +
    "</p>";
}
platforms.forEach(([name, symbol], i) => {
  for (const target of [".tabs", ".platforms"]) {
    const button = document.createElement("button");
    button.innerHTML = icon(symbol) + name;
    button.onclick = () => {
      select(i);
      if (target === ".platforms") location.hash = "download";
    };
    $(target).append(button);
  }
});
const agent = navigator.userAgent;
const isIpadDesktopUA = navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1;
const detected = /Android/i.test(agent)
  ? 3
  : /iPhone|iPad|iPod/i.test(agent) || isIpadDesktopUA
    ? 4
    : /Macintosh|Mac OS X/i.test(agent)
      ? 1
      : /Windows/.test(agent)
        ? 0
        : /Linux/.test(agent)
          ? 2
          : -1;
select(Math.max(detected, 0));
if (detected < 0) {
  $("#quick").href = "#download";
  $("#quick").textContent = "Выбрать платформу";
}

// Show clean shared-folder invite card when someone opens ?folder=rt_...
const sharedFolderCode = new URLSearchParams(location.search).get("folder")?.trim() || "";
if (/^rt_[a-z0-9]{8,24}$/.test(sharedFolderCode)) {
  const banner = document.createElement("div");
  banner.style.cssText =
    "margin:0 0 20px;padding:16px 18px;border-radius:16px;border:1px solid rgba(255,255,255,0.18);background:rgba(255,255,255,0.06);backdrop-filter:blur(16px);display:flex;flex-direction:column;gap:10px;max-width:460px";
  banner.innerHTML = `
    <div style="font-size:11px;font-weight:700;letter-spacing:0.08em;opacity:0.7">ПРИГЛАШЕНИЕ В ОБЩУЮ ПАПКУ RUZTUNE</div>
    <div id="sharedFolderTitle" style="font-size:18px;font-weight:700">Общая папка · ${sharedFolderCode}</div>
    <div id="sharedFolderMeta" style="font-size:13px;opacity:0.75">Откройте RuzTune → Плейлисты → «+» → «Присоединиться по ссылке» и вставьте код ниже.</div>
    <div style="display:flex;gap:8px;flex-wrap:wrap;align-items:center">
      <code style="padding:7px 10px;border-radius:10px;background:rgba(0,0,0,0.35);font-size:13px;font-weight:700">${sharedFolderCode}</code>
      <button id="copyInviteCodeBtn" class="primary" type="button" style="padding:8px 14px;font-size:13px;cursor:pointer">Скопировать код</button>
    </div>
  `;
  const intro = $(".hero .intro");
  if (intro) intro.prepend(banner);
  banner.querySelector("#copyInviteCodeBtn")?.addEventListener("click", async (e) => {
    try {
      await navigator.clipboard.writeText(sharedFolderCode);
      e.currentTarget.textContent = "Скопировано!";
    } catch {
      e.currentTarget.textContent = sharedFolderCode;
    }
  });
  fetch(`https://ruztune-sync.netlify.app/api/folders/${sharedFolderCode}`)
    .then((r) => (r.ok ? r.json() : null))
    .then((data) => {
      if (!data?.folder) return;
      const tEl = $("#sharedFolderTitle");
      const mEl = $("#sharedFolderMeta");
      if (tEl) tEl.textContent = `«${data.folder.title}»`;
      if (mEl) {
        const cnt = (data.folder.tracks || []).length;
        const mem = (data.folder.members || []).length;
        mEl.textContent = `${cnt} трек(ов) • ${mem} участн. Вставьте код в RuzTune → Плейлисты → «+» → «Присоединиться по ссылке».`;
      }
    })
    .catch(() => {});
}
