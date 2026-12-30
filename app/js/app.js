// RuzTune — Multi-Source Music Player
import { api } from "./api.js";
import { getContrastOnAccent, hexToRgb, mountColorWheel } from "./colorWheel.js";

window.__RUZTUNE_PLATFORM__ ??= { os: "web", mobile: false };
const mobileLayout = () => window.__RUZTUNE_PLATFORM__.mobile || matchMedia("(max-width: 768px)").matches;
function isMacPlatform() {
  const os = window.__RUZTUNE_PLATFORM__?.os;
  if (os === "macos") return true;
  if (os && os !== "web") return false;
  return /Mac|Macintosh|MacIntel/i.test(navigator.platform || navigator.userAgent || "");
}
function getDefaultHotkeys() {
  if (isMacPlatform()) {
    return {
      playPause: "Space",
      nextTrack: "Alt+ArrowRight",
      prevTrack: "Alt+ArrowLeft",
      toggleHud: "Alt+KeyH",
      fullscreen: "Meta+Ctrl+KeyF",
    };
  }
  return {
    playPause: "Space",
    nextTrack: "Shift+ArrowRight",
    prevTrack: "Shift+ArrowLeft",
    toggleHud: "KeyH+KeyJ",
    fullscreen: "Alt+Enter",
  };
}

const DEFAULT_SETTINGS = {
  theme: "dark", // "dark" | "amoled" | "light"
  accent: "#A3E635",
  dynamicAccent: false,
  accentLogos: false,
  blur: 28,
  density: "normal",
  overlayEnabled: false,
  overlayPos: 8,
  overlaySize: "expanded",
  overlayOpacity: 92,
  clickThrough: false,
  playlistsCollapsed: false,
  volume: 0.8,
  playbackRate: 1,
  smoothFade: true,
  syncLikes: false,
  hideUpdateNotice: false,
  shuffle: false,
  repeat: "off",
  eq: {
    enabled: false,
    preset: "flat",
    bands: [0, 0, 0, 0, 0],
  },
  mixPrefs: {
    mood: "",
    familiarity: "",
    language: "",
  },
  subscribedArtists: [],
  hotkeys: getDefaultHotkeys(),
};

const PRESET_SWATCHES = ["#A3E635", "#38BDF8", "#A78BFA", "#FB7185", "#FBBF24", "#34D399"];
const EQ_BANDS = [
  { freq: 60, label: "60 Гц", sub: "Бас", type: "lowshelf" },
  { freq: 230, label: "230 Гц", sub: "Низ", type: "peaking" },
  { freq: 910, label: "910 Гц", sub: "Вокал", type: "peaking" },
  { freq: 3600, label: "3.6 кГц", sub: "Чётк.", type: "peaking" },
  { freq: 14000, label: "14 кГц", sub: "Верх", type: "highshelf" },
];
const EQ_PRESETS = [
  { id: "flat", label: "Ровный", bands: [0, 0, 0, 0, 0] },
  { id: "bass", label: "Бас+", bands: [6, 4, 0, 1, 2] },
  { id: "pop", label: "Поп", bands: [-1, 2, 4, 2, 1] },
  { id: "rock", label: "Рок", bands: [4, 2, -1, 3, 5] },
  { id: "electronic", label: "Электро", bands: [5, 2, 0, 3, 5] },
  { id: "vocal", label: "Вокал", bands: [-2, 1, 5, 3, 1] },
  { id: "club", label: "Клуб", bands: [5, 3, 1, 2, 4] },
  { id: "jazz", label: "Джаз", bands: [3, 1, 2, 3, 2] },
];
const GENRE_CARDS = [
  { id: "pop", title: "Поп", genreId: 2, c1: "#38bdf8", c2: "#818cf8" },
  { id: "hiphop", title: "Хип-хоп", genreId: 3, c1: "#6366f1", c2: "#ec4899" },
  { id: "rock", title: "Рок", genreId: 1, c1: "#f97316", c2: "#ef4444" },
  { id: "electronic", title: "Электроника", genreId: 5, c1: "#06b6d4", c2: "#3b82f6" },
  { id: "rap", title: "Рэп", genreId: 3, c1: "#8b5cf6", c2: "#0ea5e9" },
  { id: "indie", title: "Инди", genreId: 17, c1: "#a855f7", c2: "#14b8a6" },
  { id: "lofi", title: "Lo-Fi", genreId: 6, c1: "#14b8a6", c2: "#6366f1" },
  { id: "metal", title: "Метал", genreId: 7, c1: "#64748b", c2: "#f43f5e" },
];
const MOOD_ACTIVITY_CARDS = [
  { id: "workout", title: "Для тренировки", sub: "Максимум энергии", query: "workout phonk энергичная", c1: "#f97316", c2: "#e11d48" },
  { id: "road", title: "В дорогу", sub: "Атмосфера трассы", query: "музыка в машину в дорогу", c1: "#0ea5e9", c2: "#4f46e5" },
  { id: "focus", title: "Для работы и учёбы", sub: "Без отвлечений", query: "ambient focus instrumental", c1: "#10b981", c2: "#0284c7" },
  { id: "evening", title: "Вечерний чилл", sub: "Спокойный ритм", query: "chillout relax вечер", c1: "#8b5cf6", c2: "#ec4899" },
  { id: "drive", title: "Драйв и фонк", sub: "Тяжёлый бас", query: "phonk drift bass", c1: "#ef4444", c2: "#7c3aed" },
  { id: "night", title: "Ночной вайб", sub: "Поздний город", query: "night synthwave ночная", c1: "#6366f1", c2: "#06b6d4" },
];
const ALGO_CARD_PALETTES = [
  { c1: "#a855f7", c2: "#38bdf8" }, // Открытия
  { c1: "#06b6d4", c2: "#34d399" }, // Новинки
  { c1: "#3b82f6", c2: "#818cf8" }, // Плейлист дня 1
  { c1: "#ec4899", c2: "#8b5cf6" }, // Плейлист дня 2
  { c1: "#f59e0b", c2: "#fb7185" }, // Плейлист дня 3
];
const RADIO_TAGS = [
  { id: "all", label: "Популярное" },
  { id: "поп", label: "Поп" },
  { id: "электроника", label: "Электроника" },
  { id: "lo-fi", label: "Lo-Fi" },
  { id: "рок", label: "Рок" },
  { id: "джаз", label: "Джаз" },
  { id: "рэп", label: "Рэп" },
  { id: "чилл", label: "Чилл" },
];

const state = {
  isDesktop: false,
  settings: structuredClone(DEFAULT_SETTINGS),
  musicDir: "",
  downloadsDir: "",

  // Navigation
  tab: mobileLayout() ? "library" : "collections", // 'library' | 'collections' | 'search' | 'playlists' | 'settings' | 'artist'
  filter: "all",  // 'all' | 'vk' | 'yandex' | 'youtube' | 'soundcloud' | 'spotify' | 'local' | 'liked'
  searchQuery: "",
  searchSources: ["vk", "yandex", "youtube", "soundcloud", "spotify"],
  searchErrors: {},
  vkSearchResults: [],
  vkSearching: false,
  sidebarCollapsed: false,
  desktopDrawerOpen: false,
  colorWheelOpen: false,
  recordingHotkey: null,

  // Modals
  vkModalOpen: false,
  activeAuthProvider: null, // null (Hub) | 'vk' | 'yandex' | 'youtube' | 'soundcloud' | 'spotify'
  vkConnecting: false,
  vkStatusText: "",
  vkError: "",
  playlistModalOpen: false,
  playlistModalMode: "local", // "local" | "shared"
  playlistModalCreatedLink: "",
  playlistModalCreatedTitle: "",
  playlistModalCreatedId: "",
  playlistModalBusy: false,
  shareFolderModalPlId: null,
  addToPlTrackId: null,
  mixPrefsModalOpen: false,
  mixPrefsDraft: null,
  discoverLoadingId: null,
  sleepTimerEndAt: 0,
  sleepTimerMinutes: 0,

  // Library & Persistent Data
  vkUser: null,
  vkToken: "",
  vkQrUrl: "",
  vkQrStatus: "idle", // "idle" | "loading" | "waiting" | "scanned" | "need_code" | "confirming" | "declined" | "expired" | "error"
  vkQrCodeBusy: false,
  vkTracks: [],
  vkTotalCount: 0,
  vkPlaylists: [],
  vkPlaylistTracks: {},
  vkPlaylistLoading: null,

  // Multi-source Providers (Yandex Music, SoundCloud, Spotify)
  ymUser: null,
  ymTracks: [],
  ymPlaylists: [],
  ymWave: [],
  ymWaveLoading: false,
  ymConnecting: false,
  ymAuth: { status: "idle", mode: "device", userCode: "", verificationUrl: "", error: "" },

  scUser: null,
  scTracks: [],
  scPlaylists: [],
  scCharts: [],
  scChartsLoading: false,
  scConnecting: false,
  scAuth: { status: "idle", error: "" },

  spUser: null,
  spTracks: [],
  spPlaylists: [],
  spConnecting: false,
  spAuth: { status: "idle", authUrl: "", error: "" },

  ytUser: null,
  ytTracks: [],
  ytPlaylists: [],
  ytConnecting: false,
  ytAuth: { status: "idle", error: "" },

  providerPlaylistTracks: {},
  providerPlaylistLoading: null,

  sharedFolderTracks: {},
  sharedFolderLoading: null,
  renderedTrackLimit: 90,

  localTracks: [],
  customPlaylists: [],
  likedIds: new Set(),
  likedTracksCache: {},
  dislikes: { tracks: [], artists: [], similar: [] },
  activePlaylistId: null,
  activeMixView: null, // MixSection when user opens a mix

  // Daily VK Mixes
  mixes: null, // { date, hero, sections }
  mixesLoading: false,

  // Radio
  radioStations: [],
  radioLoading: false,
  radioQuery: "",
  radioTag: "all",

  // Playback
  currentItem: null,
  activeQueue: [],
  playHistory: [],
  playForwardStack: [],
  isPlaying: false,
  currentTime: 0,
  duration: 0,
  muted: false,
  dynamicCoverColor: null,
  fullPlayerOpen: false,
  fullPlayerQueueOpen: false,
  fullPlayerSheetTab: "queue", // "queue" | "lyrics"
  fullPlayerHasSwiped: false,
  fullPlayerSeeking: false,
  desktopNpTab: "queue", // "queue" | "lyrics"
  lyricsModalOpen: false,
  updateNotice: null,
  lyricsTrackId: "",
  lyricsLoading: false,
  lyricsData: null,
  lyricsActiveIdx: -1,
  lyricsUserScrollUntil: 0,
  artistPicker: null, // { names, preferredSource, avatars }
  artistHistory: [],
  artistReturnTab: "library",
  artistView: null,
};

const lyricsClientCache = new Map();
let lyricsReqSeq = 0;
let artistReqSeq = 0;
let marqueeResizeTimer = null;

let wheelController = null;
let radioSearchTimer = null;
let vkSearchTimer = null;
let lastHudSyncAt = 0;
const coverColorCache = new Map();

const SVG = {
  music: `<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>`,
  musicLg: `<svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>`,
  radio: `<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4.9 19.1C1 15.2 1 8.8 4.9 4.9"/><path d="M7.8 16.2c-2.3-2.3-2.3-6.1 0-8.5"/><circle cx="12" cy="12" r="2"/><path d="M16.2 7.8c2.3 2.3 2.3 6.1 0 8.5"/><path d="M19.1 4.9C23 8.8 23 15.1 19.1 19"/></svg>`,
  panel: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9"><rect x="3" y="3" width="18" height="18" rx="4"/><line x1="9" y1="3" x2="9" y2="21"/></svg>`,
  search: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5" stroke-linecap="round"/></svg>`,
  settings: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.604.852.997 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"/></svg>`,
  play: `<svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor"><polygon points="6,4 20,12 6,20"/></svg>`,
  pause: `<svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor"><rect x="5.5" y="4" width="4.5" height="16" rx="1.5"/><rect x="14" y="4" width="4.5" height="16" rx="1.5"/></svg>`,
  prev: `<svg width="17" height="17" viewBox="0 0 24 24" fill="currentColor"><polygon points="19 20 9 12 19 4 19 20"/><rect x="4" y="5" width="2.2" height="14" rx="1"/></svg>`,
  next: `<svg width="17" height="17" viewBox="0 0 24 24" fill="currentColor"><polygon points="5 4 15 12 5 20 5 4"/><rect x="17.8" y="5" width="2.2" height="14" rx="1"/></svg>`,
  shuffle: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="16 3 21 3 21 8"/><line x1="4" y1="20" x2="21" y2="3"/><polyline points="21 16 21 21 16 21"/><line x1="15" y1="15" x2="21" y2="21"/><line x1="4" y1="4" x2="9" y2="9"/></svg>`,
  repeat: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/></svg>`,
  heart: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9"><path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"/></svg>`,
  heartFill: `<svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor"><path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"/></svg>`,
  dislike: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round"><path d="M10 15v4a3 3 0 0 0 3 3l4-9V2H5.72a2 2 0 0 0-2 1.7l-1.38 9a2 2 0 0 0 2 2.3z"/><path d="M17 2h2.67A2.31 2.31 0 0 1 22 4v7a2.31 2.31 0 0 1-2.33 2H17"/></svg>`,
  userBan: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round"><circle cx="9" cy="7" r="4"/><path d="M2 21v-2a4 4 0 0 1 4-4h6"/><circle cx="18" cy="17" r="4"/><line x1="15.2" y1="14.2" x2="20.8" y2="19.8"/></svg>`,
  similarOff: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round"><path d="M3 3l18 18"/><path d="M9 18V9.5"/><path d="M12.5 6.4 21 5v10"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>`,
  volume: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07" stroke-linecap="round"/></svg>`,
  volumeMute: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="23" y1="9" x2="17" y2="15"/><line x1="17" y1="9" x2="23" y2="15"/></svg>`,
  pip: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9"><rect x="2" y="4" width="20" height="16" rx="4"/><rect x="11" y="11" width="8" height="6" rx="2" fill="currentColor"/></svg>`,
  shield: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/></svg>`,
  key: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9"><circle cx="7.5" cy="15.5" r="5.5"/><path d="m21 2-9.6 9.6" stroke-linecap="round"/><path d="m15.5 7.5 3 3L22 7l-3-3" stroke-linecap="round"/></svg>`,
  plus: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg>`,
  trash: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/></svg>`,
  download: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>`,
  folder: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>`,
  close: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>`,
  check: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="#0a0b0d" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`,
  checkCurrent: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`,
  link: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/></svg>`,
  disc: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9"><circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="3"/></svg>`,
  refresh: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><polyline points="23 4 23 10 17 10"/><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/></svg>`,
  back: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 18 9 12 15 6"/></svg>`,
  chevron: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><polyline points="6 9 12 15 18 9"/></svg>`,
  chevronDownLg: `<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="6 9 12 15 18 9"/></svg>`,
  chevronRight: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="9 18 15 12 9 6"/></svg>`,
  sliders: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/></svg>`,
  queue: `<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="8" y1="6" x2="21" y2="6"/><line x1="8" y1="12" x2="21" y2="12"/><line x1="8" y1="18" x2="21" y2="18"/><line x1="3" y1="6" x2="3.01" y2="6"/><line x1="3" y1="12" x2="3.01" y2="12"/><line x1="3" y1="18" x2="3.01" y2="18"/></svg>`,
  user: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/></svg>`,
  users: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/></svg>`,
  copy: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>`,
  logout: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/><polyline points="16 17 21 12 16 7"/><line x1="21" y1="12" x2="9" y2="12"/></svg>`,
  sparkles: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m12 3-1.9 5.8a2 2 0 0 1-1.3 1.3L3 12l5.8 1.9a2 2 0 0 1 1.3 1.3L12 21l1.9-5.8a2 2 0 0 1 1.3-1.3L21 12l-5.8-1.9a2 2 0 0 1-1.3-1.3L12 3Z"/></svg>`,
  lyrics: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/><line x1="8" y1="9" x2="16" y2="9"/><line x1="8" y1="13" x2="13" y2="13"/></svg>`,
  expand: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 3 21 3 21 9"/><polyline points="9 21 3 21 3 15"/><line x1="21" y1="3" x2="14" y2="10"/><line x1="3" y1="21" x2="10" y2="14"/></svg>`,
  home: `<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m3 10 9-7 9 7v10a2 2 0 0 1-2 2h-4a1 1 0 0 1-1-1v-6h-4v6a1 1 0 0 1-1 1H5a2 2 0 0 1-2-2Z"/></svg>`,
};

function renderCoverImg(coverUrl, extraAttrs = "") {
  if (!coverUrl) return "";
  return `<img src="${escapeHtml(coverUrl)}" alt="" loading="lazy" decoding="async" referrerpolicy="no-referrer" data-cover-raw="${escapeHtml(coverUrl)}" ${extraAttrs} />`;
}

function trackNormKey(t) {
  if (!t) return "";
  const a = String(t.artist || "").trim().toLowerCase().replace(/\s+/g, " ");
  const b = String(t.title || "").trim().toLowerCase().replace(/\s+/g, " ");
  return a && b ? `${a}|${b}` : "";
}

function dedupeTracks(tracks) {
  const out = [];
  const seenIds = new Set();
  const seenKeys = new Map();
  for (const t of tracks || []) {
    if (!t || !t.id) continue;
    if (seenIds.has(t.id)) continue;
    const nk = trackNormKey(t);
    if (nk) {
      const prevDur = seenKeys.get(nk);
      const curDur = Number(t.duration || 0);
      if (prevDur !== undefined && (curDur === 0 || prevDur === 0 || Math.abs(prevDur - curDur) <= 5)) {
        continue;
      }
      seenKeys.set(nk, curDur);
    }
    seenIds.add(t.id);
    out.push(t);
  }
  return out;
}

function getCurrentUserLabel() {
  if (state.vkUser) return getVkDisplayName(state.vkUser);
  if (state.ymUser) return state.ymUser.name || "Яндекс";
  if (state.ytUser) return state.ytUser.name || "YouTube Music";
  if (state.spUser) return state.spUser.name || "Spotify";
  if (state.scUser) return state.scUser.name || "SoundCloud";
  return "Участник";
}

function toSharedTrackMeta(track) {
  const src = track.source || (track.vkOwnerId && track.vkAudioId ? "vk" : "local");
  const nativeId = track.nativeId || (track.vkOwnerId && track.vkAudioId ? `${track.vkOwnerId}_${track.vkAudioId}` : track.id);
  const key = track.sharedKey || (src === "vk" && track.vkOwnerId && track.vkAudioId ? `vk_${track.vkOwnerId}_${track.vkAudioId}` : `${src}_${nativeId}`);
  return {
    key,
    source: src,
    nativeId: String(nativeId || ""),
    vkOwnerId: track.vkOwnerId ?? null,
    vkAudioId: track.vkAudioId ?? null,
    artist: track.artist || "",
    title: track.title || "",
    album: track.album || getSourceLabel(src),
    cover: track.cover || null,
    duration: Number(track.duration || 0),
  };
}

async function copyTextToClipboard(text) {
  if (!text) return false;
  try {
    if (navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {}
  try {
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.setAttribute("readonly", "");
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand("copy");
    ta.remove();
    return ok;
  } catch {
    return false;
  }
}

function renderEqWaves(playing, large = false) {
  return `<span class="eq-waves ${playing ? "playing" : "paused"} ${large ? "lg" : ""}" aria-hidden="true"><span></span><span></span><span></span><span></span></span>`;
}

function escapeHtml(str) {
  return String(str ?? "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

function formatTime(sec) {
  if (!Number.isFinite(sec) || sec < 0) return "0:00";
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${String(s).padStart(2, "0")}`;
}

function formatHotkeyLabel(combo) {
  const mac = isMacPlatform();
  const parts = String(combo || "")
    .split("+")
    .filter(Boolean)
    .map((p) => {
      if (p === "Meta") return mac ? "⌘" : "Win";
      if (p === "Alt") return mac ? "⌥" : "Alt";
      if (p === "Ctrl") return mac ? "⌃" : "Ctrl";
      if (p === "Shift") return mac ? "⇧" : "Shift";
      if (p === "Space") return "Пробел";
      if (p === "Enter" || p === "NumpadEnter") return mac ? "↵" : "Enter";
      if (p === "Backspace") return mac ? "⌫" : "Backspace";
      if (p === "Escape") return mac ? "⎋" : "Esc";
      if (p === "ArrowRight") return "→";
      if (p === "ArrowLeft") return "←";
      if (p === "ArrowUp") return "↑";
      if (p === "ArrowDown") return "↓";
      return p.replace(/^Key/, "").replace(/^Digit/, "");
    });
  return mac ? parts.join(" ") : parts.join(" + ");
}

function showToast(msg, duration = 3200, opts = null) {
  const toast = document.getElementById("appToast");
  const txt = document.getElementById("appToastText");
  const actBtn = document.getElementById("appToastAction");
  if (!toast || !txt) return;
  txt.textContent = msg;
  if (actBtn) {
    if (opts && opts.actionLabel && typeof opts.onAction === "function") {
      actBtn.textContent = opts.actionLabel;
      actBtn.classList.remove("hidden");
      actBtn.onclick = (e) => {
        e.stopPropagation();
        toast.classList.remove("show");
        clearTimeout(showToast._t);
        opts.onAction();
      };
    } else {
      actBtn.textContent = "";
      actBtn.classList.add("hidden");
      actBtn.onclick = null;
    }
  }
  toast.classList.add("show");
  clearTimeout(showToast._t);
  if (duration > 0) showToast._t = setTimeout(() => toast.classList.remove("show"), duration);
}

// ===== Theme, Cover Color Extraction & Persistence =====
function getEffectiveAccent() {
  if (state.settings.dynamicAccent && state.dynamicCoverColor) {
    return state.dynamicCoverColor;
  }
  return state.settings.accent;
}

function rgbToHsl(r, g, b) {
  r /= 255; g /= 255; b /= 255;
  const max = Math.max(r, g, b), min = Math.min(r, g, b);
  let h = 0, s = 0;
  const l = (max + min) / 2;
  if (max !== min) {
    const d = max - min;
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) / 6;
    else if (max === g) h = ((b - r) / d + 2) / 6;
    else h = ((r - g) / d + 4) / 6;
  }
  return { h, s, l };
}

function hslToHex(h, s, l) {
  const hue2rgb = (p, q, t) => {
    if (t < 0) t += 1;
    if (t > 1) t -= 1;
    if (t < 1 / 6) return p + (q - p) * 6 * t;
    if (t < 1 / 2) return q;
    if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
    return p;
  };
  let r, g, b;
  if (s === 0) { r = g = b = l; }
  else {
    const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
    const p = 2 * l - q;
    r = hue2rgb(p, q, h + 1 / 3);
    g = hue2rgb(p, q, h);
    b = hue2rgb(p, q, h - 1 / 3);
  }
  const toHex = (x) => Math.round(x * 255).toString(16).padStart(2, "0");
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`.toUpperCase();
}

function extractDominantColorFromCover(coverUrl) {
  return new Promise((resolve) => {
    if (!coverUrl) { resolve(null); return; }
    if (coverColorCache.has(coverUrl)) {
      resolve(coverColorCache.get(coverUrl));
      return;
    }
    const img = new Image();
    img.crossOrigin = "anonymous";
    const src = coverUrl.startsWith("http://") || coverUrl.startsWith("https://")
      ? `/api/cover-proxy?url=${encodeURIComponent(coverUrl)}`
      : coverUrl;

    img.onload = () => {
      try {
        const size = 32;
        const canvas = document.createElement("canvas");
        canvas.width = size;
        canvas.height = size;
        const ctx = canvas.getContext("2d", { willReadFrequently: true });
        ctx.drawImage(img, 0, 0, size, size);
        const data = ctx.getImageData(0, 0, size, size).data;

        // Quantize into 24 hue buckets weighted by vibrancy
        const buckets = Array.from({ length: 24 }, () => ({ score: 0, r: 0, g: 0, b: 0, w: 0 }));
        let fallbackR = 0, fallbackG = 0, fallbackB = 0, fallbackCnt = 0;

        for (let i = 0; i < data.length; i += 4) {
          if (data[i + 3] < 120) continue;
          const r = data[i], g = data[i + 1], b = data[i + 2];
          fallbackR += r; fallbackG += g; fallbackB += b; fallbackCnt++;
          const { h, s, l } = rgbToHsl(r, g, b);
          if (l < 0.12 || l > 0.92 || s < 0.16) continue;
          const idx = Math.min(23, Math.floor(h * 24));
          const weight = (s * s) * (1 - Math.abs(l - 0.52) * 1.15);
          if (weight > 0) {
            buckets[idx].score += weight;
            buckets[idx].r += r * weight;
            buckets[idx].g += g * weight;
            buckets[idx].b += b * weight;
            buckets[idx].w += weight;
          }
        }

        let best = null;
        for (const bkt of buckets) {
          if (bkt.w > 0 && (!best || bkt.score > best.score)) best = bkt;
        }

        let hex = null;
        if (best && best.w > 0) {
          const avgR = best.r / best.w;
          const avgG = best.g / best.w;
          const avgB = best.b / best.w;
          const hsl = rgbToHsl(avgR, avgG, avgB);
          // Ensure harmonious vivid contrast on dark/light surfaces
          const niceS = Math.max(0.54, Math.min(0.92, hsl.s));
          const niceL = Math.max(0.52, Math.min(0.68, hsl.l));
          hex = hslToHex(hsl.h, niceS, niceL);
        } else if (fallbackCnt > 0) {
          const hsl = rgbToHsl(fallbackR / fallbackCnt, fallbackG / fallbackCnt, fallbackB / fallbackCnt);
          hex = hslToHex(hsl.h, Math.max(0.35, hsl.s), 0.6);
        }

        if (hex) coverColorCache.set(coverUrl, hex);
        resolve(hex);
      } catch {
        resolve(null);
      }
    };
    img.onerror = () => resolve(null);
    img.src = src;
  });
}

async function syncDynamicAccentForCurrentItem() {
  if (!state.settings.dynamicAccent) {
    state.dynamicCoverColor = null;
    applyThemeTokens();
    pushNowPlayingToBackend(true);
    return;
  }
  const cover = state.currentItem?.cover;
  if (!cover) {
    state.dynamicCoverColor = null;
    applyThemeTokens();
    pushNowPlayingToBackend(true);
    return;
  }
  const extracted = await extractDominantColorFromCover(cover);
  if (state.currentItem?.cover !== cover || !state.settings.dynamicAccent) return;
  state.dynamicCoverColor = extracted;
  applyThemeTokens();
  pushNowPlayingToBackend(true);
  const dot = document.getElementById("dynamicAccentDot");
  const label = document.getElementById("dynamicAccentHex");
  if (dot && extracted) dot.style.background = extracted;
  if (label && extracted) label.textContent = extracted;
}

function applyThemeTokens() {
  const root = document.documentElement;
  const { theme, blur, density } = state.settings;
  const accent = getEffectiveAccent();
  const effTheme = theme === "light" || theme === "amoled" ? theme : "dark";
  const safeBlur = Math.max(0, Math.min(44, Number(blur ?? 28)));
  const { r, g, b } = hexToRgb(accent);
  root.setAttribute("data-theme", effTheme);
  root.setAttribute("data-density", density === "compact" ? "compact" : "normal");
  root.setAttribute("data-accent-logos", state.settings.accentLogos ? "on" : "off");
  const metaTheme = document.querySelector('meta[name="theme-color"]');
  if (metaTheme) {
    metaTheme.setAttribute("content", effTheme === "light" ? "#EDF0F5" : effTheme === "amoled" ? "#000000" : "#0A0B0D");
  }
  root.style.setProperty("--accent", accent);
  root.style.setProperty("--accent-rgb", `${r}, ${g}, ${b}`);
  root.style.setProperty("--accent-hover", accent);
  root.style.setProperty("--accent-subtle", `rgba(${r}, ${g}, ${b}, 0.14)`);
  root.style.setProperty("--accent-glow", `rgba(${r}, ${g}, ${b}, 0.3)`);
  root.style.setProperty("--text-on-accent", getContrastOnAccent(accent));
  root.style.setProperty("--blur-amt", `${safeBlur}px`);
  // Scale glass translucency with blur so slider changes are immediately visible on all platforms
  const frost = safeBlur / 44;
  if (effTheme === "light") {
    const a1 = (0.94 - frost * 0.28).toFixed(2);
    const a2 = (0.97 - frost * 0.16).toFixed(2);
    root.style.setProperty("--bg-glass", `rgba(255, 255, 255, ${a1})`);
    root.style.setProperty("--bg-glass-strong", `rgba(255, 255, 255, ${a2})`);
  } else if (effTheme === "amoled") {
    const a1 = (0.96 - frost * 0.24).toFixed(2);
    const a2 = (0.98 - frost * 0.12).toFixed(2);
    root.style.setProperty("--bg-glass", `rgba(0, 0, 0, ${a1})`);
    root.style.setProperty("--bg-glass-strong", `rgba(4, 4, 6, ${a2})`);
  } else {
    const a1 = (0.94 - frost * 0.34).toFixed(2);
    const a2 = (0.97 - frost * 0.2).toFixed(2);
    root.style.setProperty("--bg-glass", `rgba(18, 21, 26, ${a1})`);
    root.style.setProperty("--bg-glass-strong", `rgba(15, 18, 23, ${a2})`);
  }
}

// ===== Web Audio 5-Band Equalizer, Playback Speed & Sleep Timer =====
let eqAudioCtx = null;
let eqSourceNode = null;
let eqFilterNodes = [];
let sleepInterval = null;
let fadeRaf = 0;

function ensureEqGraph() {
  if (eqAudioCtx) {
    if (eqAudioCtx.state === "suspended") eqAudioCtx.resume().catch(() => {});
    return true;
  }
  const Ctx = window.AudioContext || window.webkitAudioContext;
  if (!Ctx || !audioEl) return false;
  try {
    if (!audioEl.crossOrigin) audioEl.crossOrigin = "anonymous";
    eqAudioCtx = new Ctx();
    eqSourceNode = eqAudioCtx.createMediaElementSource(audioEl);
    eqFilterNodes = EQ_BANDS.map((b) => {
      const f = eqAudioCtx.createBiquadFilter();
      f.type = b.type;
      f.frequency.value = b.freq;
      if (b.type === "peaking") f.Q.value = 1.1;
      f.gain.value = 0;
      return f;
    });
    let prev = eqSourceNode;
    for (const node of eqFilterNodes) {
      prev.connect(node);
      prev = node;
    }
    prev.connect(eqAudioCtx.destination);
    return true;
  } catch {
    eqAudioCtx = null;
    eqFilterNodes = [];
    return false;
  }
}

function applyEqSettings() {
  const eq = state.settings.eq || DEFAULT_SETTINGS.eq;
  if (eq.enabled) ensureEqGraph();
  if (!eqAudioCtx || eqFilterNodes.length === 0) return;
  const now = eqAudioCtx.currentTime;
  const bands = Array.isArray(eq.bands) ? eq.bands : [0, 0, 0, 0, 0];
  eqFilterNodes.forEach((node, i) => {
    const target = eq.enabled ? Math.max(-12, Math.min(12, Number(bands[i]) || 0)) : 0;
    node.gain.setTargetAtTime(target, now, 0.025);
  });
}

function applyPlaybackRate() {
  const rate = Number(state.settings.playbackRate) || 1;
  const effRate = state.currentItem?.isRadio ? 1 : rate;
  if (isNativeIosAudio()) {
    sendNativeIosAudio({ action: "rate", value: effRate });
  }
  if (audioEl) audioEl.playbackRate = effRate;
}

let fadeFallbackTimer = null;

function cancelVolumeFade() {
  cancelAnimationFrame(fadeRaf);
  clearTimeout(fadeFallbackTimer);
  fadeFallbackTimer = null;
}

function fadeAudioVolume(from, to, ms, onDone) {
  cancelVolumeFade();
  if (!state.settings.smoothFade || ms <= 0 || document.hidden) {
    audioEl.volume = Math.max(0, Math.min(1, to));
    onDone?.();
    return;
  }
  const start = performance.now();
  let finished = false;
  const finish = () => {
    if (finished) return;
    finished = true;
    cancelVolumeFade();
    audioEl.volume = Math.max(0, Math.min(1, to));
    onDone?.();
  };
  fadeFallbackTimer = setTimeout(finish, ms + 80);
  const step = (now) => {
    if (finished) return;
    if (document.hidden) {
      finish();
      return;
    }
    const t = Math.min(1, (now - start) / ms);
    audioEl.volume = Math.max(0, Math.min(1, from + (to - from) * t));
    if (t < 1) fadeRaf = requestAnimationFrame(step);
    else finish();
  };
  fadeRaf = requestAnimationFrame(step);
}

function setSleepTimer(minutes) {
  clearInterval(sleepInterval);
  sleepInterval = null;
  if (!minutes || minutes <= 0) {
    state.sleepTimerEndAt = 0;
    state.sleepTimerMinutes = 0;
    showToast("Таймер сна выключен");
    if (state.tab === "settings") renderApp(false);
    return;
  }
  state.sleepTimerMinutes = minutes;
  state.sleepTimerEndAt = Date.now() + minutes * 60 * 1000;
  showToast(`Таймер сна установлен на ${minutes} мин`);
  sleepInterval = setInterval(() => {
    const leftMs = state.sleepTimerEndAt - Date.now();
    if (leftMs <= 0) {
      clearInterval(sleepInterval);
      sleepInterval = null;
      state.sleepTimerEndAt = 0;
      state.sleepTimerMinutes = 0;
      if (!isAudioPaused()) {
        if (isNativeIosAudio()) {
          pausePlayback(true);
        } else {
          const curVol = state.muted ? 0 : state.settings.volume;
          fadeAudioVolume(curVol, 0, 600, () => {
            audioEl.pause();
            audioEl.volume = curVol;
            state.isPlaying = false;
            pushNowPlayingToBackend(true);
            renderApp(false);
          });
        }
      }
      showToast("Таймер сна сработал — воспроизведение остановлено");
    } else {
      const lbl = document.getElementById("sleepTimerRemainLabel");
      if (lbl) lbl.textContent = `Осталось ${Math.ceil(leftMs / 60000)} мин`;
    }
  }, 5000);
  if (state.tab === "settings") renderApp(false);
}

function getVkFirstName(user) {
  if (!user) return "";
  const fn = String(user.firstName ?? user.first_name ?? "").trim();
  const sn = String(user.screenName ?? user.screen_name ?? "").trim();
  return fn || sn || "Аккаунт VK";
}

function getVkDisplayName(user) {
  if (!user) return "";
  const fn = String(user.firstName ?? user.first_name ?? "").trim();
  const ln = String(user.lastName ?? user.last_name ?? "").trim();
  const full = `${fn} ${ln}`.trim();
  if (full) return full;
  const sn = String(user.screenName ?? user.screen_name ?? "").trim();
  return sn || "Аккаунт ВКонтакте";
}

let _vkTrackIdx = { ref: null, len: -1, firstId: null, lastId: null, byId: new Map(), byAudioId: new Map(), byNorm: new Map() };

function getVkTrackIndex() {
  const arr = state.vkTracks;
  const len = arr.length;
  const firstId = len > 0 ? arr[0]?.id : null;
  const lastId = len > 0 ? arr[len - 1]?.id : null;
  if (_vkTrackIdx.ref === arr && _vkTrackIdx.len === len && _vkTrackIdx.firstId === firstId && _vkTrackIdx.lastId === lastId) {
    return _vkTrackIdx;
  }
  const byId = new Map();
  const byAudioId = new Map();
  const byNorm = new Map();
  for (let i = 0; i < len; i++) {
    const t = arr[i];
    if (!t) continue;
    byId.set(t.id, t);
    if (t.vkAudioId && !byAudioId.has(t.vkAudioId)) byAudioId.set(t.vkAudioId, t);
    const nt = (t.title || "").trim().toLowerCase();
    const na = (t.artist || "").trim().toLowerCase();
    if (nt && na) {
      const k = `${na}|${nt}`;
      if (!byNorm.has(k)) byNorm.set(k, t);
    }
  }
  _vkTrackIdx = { ref: arr, len, firstId, lastId, byId, byAudioId, byNorm };
  return _vkTrackIdx;
}

function findMyVkTrack(track) {
  if (!track || track.isRadio || state.vkTracks.length === 0) return null;
  const idx = getVkTrackIndex();
  const direct = idx.byId.get(track.id);
  if (direct) return direct;
  if (track.vkAudioId && state.vkUser?.id && track.vkOwnerId === state.vkUser.id) {
    const byAid = idx.byAudioId.get(track.vkAudioId);
    if (byAid) return byAid;
  }
  const normT = (track.title || "").trim().toLowerCase();
  const normA = (track.artist || "").trim().toLowerCase();
  if (normT && normA) {
    return idx.byNorm.get(`${normA}|${normT}`) || null;
  }
  return null;
}

function getConnectedSources() {
  const list = [];
  if (state.vkUser && state.vkToken) list.push("vk");
  if (state.ymUser) list.push("yandex");
  if (state.ytUser) list.push("youtube");
  if (state.scUser) list.push("soundcloud");
  if (state.spUser) list.push("spotify");
  return list;
}

function getSourceLabel(source) {
  if (source === "vk") return "VK Музыка";
  if (source === "yandex") return "Яндекс Музыка";
  if (source === "youtube") return "YouTube Music";
  if (source === "soundcloud") return "SoundCloud";
  if (source === "spotify") return "Spotify";
  return "Папка RuzTune";
}

const PROVIDER_LOGOS = {
  vk: "/assets/providers/vk.png",
  yandex: "/assets/providers/yandex.png",
  youtube: "/assets/providers/youtube.png",
  soundcloud: "/assets/providers/soundcloud.png",
  spotify: "/assets/providers/spotify.png",
};

function renderProviderLogo(source, size = 18, extraCls = "") {
  const src = PROVIDER_LOGOS[source];
  if (!src) return "";
  const label = getSourceLabel(source);
  return `<span class="prov-logo-box prov-${source} ${extraCls}" style="width:${size}px;height:${size}px" title="${escapeHtml(label)}"><img class="prov-logo-orig" src="${src}" alt="${escapeHtml(label)}" loading="lazy" draggable="false" /><span class="prov-logo-tinted" aria-hidden="true"></span></span>`;
}

function getSourceBadgeHtml(source) {
  if (!PROVIDER_LOGOS[source]) return "";
  return `<span class="src-logo-badge" title="${escapeHtml(getSourceLabel(source))}">${renderProviderLogo(source, 15)}</span>`;
}

function getAllLibraryTracks() {
  return dedupeTracks([
    ...state.vkTracks,
    ...state.ymTracks,
    ...state.ytTracks,
    ...state.scTracks,
    ...state.spTracks,
    ...state.localTracks,
  ]);
}

function isStreamProviderTrack(track) {
  if (!track || track.isRadio) return false;
  if (track.vkOwnerId && track.vkAudioId) return true;
  return (track.source === "yandex" || track.source === "youtube" || track.source === "soundcloud" || track.source === "spotify") && Boolean(track.nativeId);
}

function canToggleTrackInProvider(track) {
  if (!track || track.isRadio) return false;
  if (track.source === "yandex") return Boolean(state.ymUser && track.nativeId);
  if (track.source === "youtube") return Boolean(state.ytUser && track.nativeId);
  if (track.source === "soundcloud") return Boolean(state.scUser && track.nativeId);
  if (track.source === "spotify") return Boolean(state.spUser && track.nativeId);
  return Boolean(state.vkToken && state.vkUser && track.vkOwnerId && track.vkAudioId);
}

function findInProviderLibrary(track) {
  if (!track || track.isRadio) return null;
  if (track.source === "yandex") {
    const nid = String(track.nativeId || "");
    const nk = trackNormKey(track);
    return state.ymTracks.find((t) => t.id === track.id || (nid && String(t.nativeId) === nid) || (nk && trackNormKey(t) === nk)) || null;
  }
  if (track.source === "youtube") {
    const nid = String(track.nativeId || "");
    const nk = trackNormKey(track);
    return state.ytTracks.find((t) => t.id === track.id || (nid && String(t.nativeId) === nid) || (nk && trackNormKey(t) === nk)) || null;
  }
  if (track.source === "soundcloud") {
    const nid = String(track.nativeId || "");
    const nk = trackNormKey(track);
    return state.scTracks.find((t) => t.id === track.id || (nid && String(t.nativeId) === nid) || (nk && trackNormKey(t) === nk)) || null;
  }
  if (track.source === "spotify") {
    const nid = String(track.nativeId || "");
    const nk = trackNormKey(track);
    return state.spTracks.find((t) => t.id === track.id || (nid && String(t.nativeId) === nid) || (nk && trackNormKey(t) === nk)) || null;
  }
  return findMyVkTrack(track);
}

async function syncTrackLikeAcrossServices(track, liked) {
  if (!state.settings.syncLikes || !track || track.isRadio) return;
  if (getConnectedSources().length < 2) return;
  try {
    const res = await api.syncLike(track, liked);
    const synced = (res.synced || []).map(getSourceLabel);
    if (synced.length > 0) {
      showToast(`${liked ? "Синхронизировано" : "Убрано"} также в: ${synced.join(", ")}`, 3200);
    }
  } catch {}
}

async function toggleTrackInProvider(track) {
  if (!track || track.isRadio) return;
  const src = track.source || (track.vkOwnerId && track.vkAudioId ? "vk" : "local");

  if (src === "yandex") {
    if (!state.ymUser) {
      showToast("Сначала подключите Яндекс Музыку");
      state.activeAuthProvider = "yandex";
      state.vkModalOpen = true;
      renderVkModal();
      return;
    }
    const existing = findInProviderLibrary(track);
    try {
      if (existing) {
        await api.deleteYandexTrack(existing.nativeId || track.nativeId);
        state.ymTracks = state.ymTracks.filter((t) => t.id !== existing.id);
        pushNowPlayingToBackend(true);
        renderApp(false);
        showToast(`Убрано из Яндекс Музыки: «${track.title}»`);
        syncTrackLikeAcrossServices(track, false);
      } else {
        await api.addYandexTrack(track.nativeId);
        if (!state.ymTracks.some((t) => t.id === track.id)) state.ymTracks.unshift(track);
        pushNowPlayingToBackend(true);
        updatePlaybackUIOnly();
        showToast(`Добавлено в Яндекс Музыку: «${track.title}»`);
        syncTrackLikeAcrossServices(track, true);
      }
    } catch (err) {
      showToast(`Яндекс Музыка: ${err.message}`);
    }
    return;
  }

  if (src === "youtube") {
    if (!state.ytUser) {
      showToast("Сначала подключите YouTube Music");
      state.activeAuthProvider = "youtube";
      state.vkModalOpen = true;
      renderVkModal();
      return;
    }
    const existing = findInProviderLibrary(track);
    try {
      if (existing) {
        await api.deleteYoutubeTrack(existing.nativeId || track.nativeId);
        state.ytTracks = state.ytTracks.filter((t) => t.id !== existing.id);
        pushNowPlayingToBackend(true);
        renderApp(false);
        showToast(`Убрано из YouTube Music: «${track.title}»`);
        syncTrackLikeAcrossServices(track, false);
      } else {
        await api.addYoutubeTrack(track.nativeId);
        if (!state.ytTracks.some((t) => t.id === track.id)) state.ytTracks.unshift(track);
        pushNowPlayingToBackend(true);
        updatePlaybackUIOnly();
        showToast(`Добавлено в YouTube Music: «${track.title}»`);
        syncTrackLikeAcrossServices(track, true);
      }
    } catch (err) {
      showToast(`YouTube Music: ${err.message}`);
    }
    return;
  }

  if (src === "soundcloud") {
    if (!state.scUser) {
      showToast("Сначала подключите SoundCloud");
      state.activeAuthProvider = "soundcloud";
      state.vkModalOpen = true;
      renderVkModal();
      return;
    }
    const existing = findInProviderLibrary(track);
    try {
      if (existing) {
        await api.deleteSoundcloudTrack(existing.nativeId || track.nativeId);
        state.scTracks = state.scTracks.filter((t) => t.id !== existing.id);
        pushNowPlayingToBackend(true);
        renderApp(false);
        showToast(`Убрано из SoundCloud: «${track.title}»`);
        syncTrackLikeAcrossServices(track, false);
      } else {
        await api.addSoundcloudTrack(track.nativeId, track);
        if (!state.scTracks.some((t) => t.id === track.id)) state.scTracks.unshift(track);
        pushNowPlayingToBackend(true);
        if (state.tab === "library") renderApp(false);
        else updatePlaybackUIOnly();
        showToast(`Добавлено в SoundCloud: «${track.title}»`);
        syncTrackLikeAcrossServices(track, true);
      }
    } catch (err) {
      showToast(`SoundCloud: ${err.message}`);
    }
    return;
  }

  if (src === "spotify") {
    if (!state.spUser) {
      showToast("Сначала подключите Spotify");
      state.activeAuthProvider = "spotify";
      state.vkModalOpen = true;
      renderVkModal();
      return;
    }
    const existing = findInProviderLibrary(track);
    try {
      if (existing) {
        await api.deleteSpotifyTrack(existing.nativeId || track.nativeId);
        state.spTracks = state.spTracks.filter((t) => t.id !== existing.id);
        pushNowPlayingToBackend(true);
        renderApp(false);
        showToast(`Убрано из Spotify: «${track.title}»`);
        syncTrackLikeAcrossServices(track, false);
      } else {
        await api.addSpotifyTrack(track.nativeId);
        if (!state.spTracks.some((t) => t.id === track.id)) state.spTracks.unshift(track);
        pushNowPlayingToBackend(true);
        updatePlaybackUIOnly();
        showToast(`Добавлено в Spotify: «${track.title}»`);
        syncTrackLikeAcrossServices(track, true);
      }
    } catch (err) {
      showToast(`Spotify: ${err.message}`);
    }
    return;
  }

  // VK Музыка
  if (!state.vkToken || !state.vkUser) {
    showToast("Сначала войдите в аккаунт ВКонтакте");
    state.activeAuthProvider = "vk";
    state.vkModalOpen = true;
    renderVkModal();
    return;
  }
  if (!track.vkOwnerId || !track.vkAudioId) {
    showToast("Этот трек нельзя добавить напрямую в VK");
    return;
  }

  const existing = findMyVkTrack(track);
  if (existing && existing.vkOwnerId && existing.vkAudioId) {
    try {
      await api.deleteVkTrack(state.vkToken, existing.vkOwnerId, existing.vkAudioId);
      state.vkTracks = state.vkTracks.filter((t) => t.id !== existing.id);
      state.vkTotalCount = Math.max(0, state.vkTotalCount - 1);
      pushNowPlayingToBackend(true);
      renderApp(false);
      showToast(`Убрано из вашей музыки ВК: «${track.title}»`);
      syncTrackLikeAcrossServices(track, false);
    } catch (err) {
      showToast(`VK: ${err.message}`);
    }
  } else {
    try {
      const res = await api.addVkTrack(state.vkToken, track.vkOwnerId, track.vkAudioId);
      const newAudioId = res.newAudioId || track.vkAudioId;
      const myOwnerId = state.vkUser.id || track.vkOwnerId;
      const addedTrack = {
        ...track,
        id: `vk_${myOwnerId}_${newAudioId}`,
        vkOwnerId: myOwnerId,
        vkAudioId: newAudioId,
        source: "vk",
      };
      if (!state.vkTracks.some((t) => t.id === addedTrack.id)) {
        state.vkTracks.unshift(addedTrack);
        state.vkTotalCount = Math.max(state.vkTotalCount + 1, state.vkTracks.length);
      }
      pushNowPlayingToBackend(true);
      updatePlaybackUIOnly();
      showToast(`Добавлено в вашу музыку ВК: «${track.title}»`);
      syncTrackLikeAcrossServices(track, true);
    } catch (err) {
      showToast(`VK: ${err.message}`);
    }
  }
}

async function toggleTrackInVk(track) {
  return toggleTrackInProvider(track);
}

// ===== Dislike ("Не нравится") System with Hold/Long-Press Action Menu =====
function normalizeDislikeText(s) {
  return String(s || "")
    .toLowerCase()
    .replace(/ё/g, "е")
    .replace(/ъ/g, "ь")
    .replace(/\([^)]*\)|\[[^\]]*\]/g, " ")
    .replace(/[^a-zа-я0-9]+/gi, " ")
    .trim()
    .replace(/\s+/g, " ");
}

function splitDislikeArtists(raw) {
  const s = String(raw || "")
    .replace(/\s+(?:feat\.?|ft\.?|x|×|&)\s+/gi, "\n")
    .replace(/[;,]/g, "\n");
  const out = [];
  const seen = new Set();
  for (const part of s.split("\n")) {
    const clean = part.trim().replace(/^[\(\[]+|[\)\]]+$/g, "").trim();
    if (!clean) continue;
    const k = clean.toLowerCase();
    if (!seen.has(k)) {
      seen.add(k);
      out.push(clean);
    }
  }
  return out.length > 0 ? out : String(raw || "").trim() ? [String(raw).trim()] : [];
}

function getPrimaryArtistName(raw) {
  return splitDislikeArtists(raw)[0] || String(raw || "").trim() || "Исполнитель";
}

function normalizeDislikeTrackKey(track) {
  if (!track) return "";
  const a = normalizeDislikeText(track.artist);
  const t = normalizeDislikeText(track.title);
  return a || t ? `${a}|${t}` : "";
}

function isTrackDislikedClient(track) {
  if (!track || track.isRadio) return false;
  const d = state.dislikes;
  if (!d) return false;
  const tid = String(track.id || "");
  const tkey = normalizeDislikeTrackKey(track);
  const artistKeys = [normalizeDislikeText(track.artist), ...splitDislikeArtists(track.artist).map(normalizeDislikeText)].filter(Boolean);
  const albNorm = normalizeDislikeText(track.album);
  const trackGid = Number(track.genreId || track.genre_id || 0);

  if (Array.isArray(d.tracks)) {
    for (const it of d.tracks) {
      if ((tid && it.id === tid) || (tkey && it.key && it.key === tkey)) return true;
    }
  }
  if (Array.isArray(d.artists)) {
    for (const it of d.artists) {
      if (it.key && artistKeys.includes(it.key)) return true;
    }
  }
  if (Array.isArray(d.similar)) {
    for (const it of d.similar) {
      if ((tid && it.trackId === tid) || (tkey && it.trackKey && it.trackKey === tkey)) return true;
      if (it.artistKey && artistKeys.includes(it.artistKey)) return true;
      if (it.albumKey && albNorm && it.albumKey === albNorm) return true;
      if (Array.isArray(it.relatedTrackKeys) && tkey && it.relatedTrackKeys.includes(tkey)) return true;
      if (Array.isArray(it.relatedArtists) && it.relatedArtists.length > 0) {
        if (it.relatedArtists.some((ra) => artistKeys.includes(ra))) return true;
      } else if (it.genreId && it.genreId !== 18 && it.genreId !== 22 && trackGid === Number(it.genreId)) {
        return true;
      }
    }
  }
  return false;
}

function purgeDislikedFromMemory() {
  const keep = (t) => !isTrackDislikedClient(t);
  if (state.mixes) {
    if (Array.isArray(state.mixes.hero?.tracks)) {
      state.mixes.hero.tracks = state.mixes.hero.tracks.filter(keep);
      state.mixes.hero.trackCount = state.mixes.hero.tracks.length;
    }
    if (Array.isArray(state.mixes.sections)) {
      for (const sec of state.mixes.sections) {
        if (Array.isArray(sec.tracks)) {
          sec.tracks = sec.tracks.filter(keep);
          sec.trackCount = sec.tracks.length;
        }
      }
    }
    if (Array.isArray(state.mixes.similar)) {
      state.mixes.similar = state.mixes.similar.filter(keep);
    }
  }
  if (Array.isArray(state.ymWave)) state.ymWave = state.ymWave.filter(keep);
  if (Array.isArray(state.scCharts)) state.scCharts = state.scCharts.filter(keep);
  if (state.activeMixView && Array.isArray(state.activeMixView.tracks)) {
    state.activeMixView.tracks = state.activeMixView.tracks.filter(keep);
    state.activeMixView.trackCount = state.activeMixView.tracks.length;
  }
}

async function removeTrackFromLibraryQuietly(track) {
  if (!track || track.isRadio) return false;
  let removed = false;
  const tasks = [];

  // Remove from Favorites if liked
  const likedIds = getLikedMatchIds(track);
  if (likedIds.length > 0) {
    removed = true;
    for (const id of likedIds) {
      state.likedIds.delete(id);
      delete state.likedTracksCache[id];
      tasks.push(api.saveFavorite(id, false, null).catch(() => {}));
    }
    _likedRevision++;
  }

  // Remove from any connected service library where this song exists
  const vkHit = findMyVkTrack(track);
  if (vkHit && state.vkToken && vkHit.vkOwnerId && vkHit.vkAudioId) {
    removed = true;
    state.vkTracks = state.vkTracks.filter((t) => t.id !== vkHit.id);
    state.vkTotalCount = Math.max(0, state.vkTotalCount - 1);
    tasks.push(api.deleteVkTrack(state.vkToken, vkHit.vkOwnerId, vkHit.vkAudioId).catch(() => {}));
  }
  const nk = trackNormKey(track);
  const ymHit = state.ymTracks.find((t) => t.id === track.id || (nk && trackNormKey(t) === nk));
  if (ymHit && state.ymUser) {
    removed = true;
    state.ymTracks = state.ymTracks.filter((t) => t.id !== ymHit.id);
    tasks.push(api.deleteYandexTrack(ymHit.nativeId || track.nativeId).catch(() => {}));
  }
  const ytHit = state.ytTracks.find((t) => t.id === track.id || (nk && trackNormKey(t) === nk));
  if (ytHit && state.ytUser) {
    removed = true;
    state.ytTracks = state.ytTracks.filter((t) => t.id !== ytHit.id);
    tasks.push(api.deleteYoutubeTrack(ytHit.nativeId || track.nativeId).catch(() => {}));
  }
  const scHit = state.scTracks.find((t) => t.id === track.id || (nk && trackNormKey(t) === nk));
  if (scHit && state.scUser) {
    removed = true;
    state.scTracks = state.scTracks.filter((t) => t.id !== scHit.id);
    tasks.push(api.deleteSoundcloudTrack(scHit.nativeId || track.nativeId).catch(() => {}));
  }
  const spHit = state.spTracks.find((t) => t.id === track.id || (nk && trackNormKey(t) === nk));
  if (spHit && state.spUser) {
    removed = true;
    state.spTracks = state.spTracks.filter((t) => t.id !== spHit.id);
    tasks.push(api.deleteSpotifyTrack(spHit.nativeId || track.nativeId).catch(() => {}));
  }

  if (tasks.length > 0) await Promise.allSettled(tasks);
  return removed;
}

function closeDislikeMenu() {
  document.getElementById("dislikeMenuBackdrop")?.remove();
  document.getElementById("dislikeMenuPopover")?.remove();
}

function openDislikeMenu(anchorEl, track) {
  closeDislikeMenu();
  if (!track || track.isRadio) return;

  const primaryArtist = getPrimaryArtistName(track.artist);
  const backdrop = document.createElement("div");
  backdrop.id = "dislikeMenuBackdrop";
  backdrop.className = "dislike-menu-backdrop";
  backdrop.addEventListener("click", (e) => {
    e.stopPropagation();
    closeDislikeMenu();
  });

  const pop = document.createElement("div");
  pop.id = "dislikeMenuPopover";
  pop.className = "dislike-menu-popover";
  pop.setAttribute("role", "menu");
  pop.innerHTML = `
    <div class="dislike-menu-head">
      <span class="dislike-menu-title">${escapeHtml(track.title || "Трек")}</span>
      <span class="dislike-menu-sub">${escapeHtml(track.artist || "")}</span>
    </div>
    <button class="dislike-menu-item is-default" type="button" data-dislike-mode="track">
      <span class="dislike-menu-ic">${SVG.dislike}</span>
      <span class="dislike-menu-copy">
        <span class="dislike-menu-lbl">Убрать эту песню из рекомендаций</span>
        <span class="dislike-menu-hint">По умолчанию · уберёт и из «Моей музыки»</span>
      </span>
    </button>
    <button class="dislike-menu-item" type="button" data-dislike-mode="artist">
      <span class="dislike-menu-ic">${SVG.userBan}</span>
      <span class="dislike-menu-copy">
        <span class="dislike-menu-lbl">Убрать этого автора</span>
        <span class="dislike-menu-hint">${escapeHtml(primaryArtist)}</span>
      </span>
    </button>
    <button class="dislike-menu-item" type="button" data-dislike-mode="similar">
      <span class="dislike-menu-ic">${SVG.similarOff}</span>
      <span class="dislike-menu-copy">
        <span class="dislike-menu-lbl">Убрать похожие песни</span>
        <span class="dislike-menu-hint">Скрыть похожие треки и исполнителей</span>
      </span>
    </button>
  `;

  pop.addEventListener("click", (e) => e.stopPropagation());
  pop.querySelectorAll("[data-dislike-mode]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const mode = btn.getAttribute("data-dislike-mode") || "track";
      closeDislikeMenu();
      applyDislike(track, mode);
    });
  });

  document.body.appendChild(backdrop);
  document.body.appendChild(pop);

  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const popRect = pop.getBoundingClientRect();
  const rect = anchorEl?.getBoundingClientRect() || { left: vw / 2, top: vh / 2, right: vw / 2, bottom: vh / 2, width: 0, height: 0 };

  let left = rect.left + rect.width / 2 - popRect.width / 2;
  left = Math.max(12, Math.min(vw - popRect.width - 12, left));
  let top = rect.top - popRect.height - 10;
  if (top < 14) top = Math.min(vh - popRect.height - 14, rect.bottom + 10);

  pop.style.left = `${Math.round(left)}px`;
  pop.style.top = `${Math.round(top)}px`;
  requestAnimationFrame(() => pop.classList.add("open"));
}

function attachDislikeInteractions(btn, getTrack) {
  if (!btn || btn.dataset.dislikeBound === "1") return;
  btn.dataset.dislikeBound = "1";
  let holdTimer = null;
  let longPressed = false;
  let suppressNextClick = false;
  let startX = 0;
  let startY = 0;

  const clearHold = () => {
    clearTimeout(holdTimer);
    holdTimer = null;
    btn.classList.remove("holding");
  };

  btn.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 && e.pointerType === "mouse") return;
    const tr = getTrack();
    if (!tr || tr.isRadio) return;
    longPressed = false;
    startX = e.clientX;
    startY = e.clientY;
    btn.classList.add("holding");
    clearTimeout(holdTimer);
    holdTimer = setTimeout(() => {
      holdTimer = null;
      longPressed = true;
      suppressNextClick = true;
      btn.classList.remove("holding");
      try { navigator.vibrate?.(15); } catch {}
      openDislikeMenu(btn, tr);
    }, 420);
  });

  btn.addEventListener("pointermove", (e) => {
    if (!holdTimer) return;
    if (Math.hypot(e.clientX - startX, e.clientY - startY) > 10) clearHold();
  });

  btn.addEventListener("pointerup", () => clearHold());
  btn.addEventListener("pointercancel", () => clearHold());
  btn.addEventListener("pointerleave", () => clearHold());

  btn.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    e.stopPropagation();
    clearHold();
    const tr = getTrack();
    if (tr && !tr.isRadio) openDislikeMenu(btn, tr);
  });

  btn.addEventListener("click", (e) => {
    e.stopPropagation();
    if (suppressNextClick || longPressed) {
      suppressNextClick = false;
      longPressed = false;
      return;
    }
    const tr = getTrack();
    if (tr && !tr.isRadio) applyDislike(tr, "track");
  });
}

async function removeDislikeEntry(mode, key, silent = false) {
  try {
    const res = await api.removeDislike(mode, key);
    if (res?.dislikes) state.dislikes = res.dislikes;
    if (!silent) {
      showToast("Возвращено в рекомендации", 2400);
      loadDailyMixes(false);
    }
    if (state.tab === "settings") renderApp(false);
  } catch (err) {
    if (!silent) showToast(`Не удалось вернуть: ${err.message}`);
  }
}

async function applyDislike(track, mode = "track") {
  if (!track || track.isRadio) return;
  closeDislikeMenu();

  const safeMode = mode === "artist" || mode === "similar" ? mode : "track";
  const primaryArtist = getPrimaryArtistName(track.artist);
  const tkey = normalizeDislikeTrackKey(track);
  const wasCurrent = Boolean(
    state.currentItem &&
      !state.currentItem.isRadio &&
      (state.currentItem.id === track.id || (tkey && normalizeDislikeTrackKey(state.currentItem) === tkey))
  );

  // Determine next track before pruning queue
  let nextTrack = null;
  const prevQueue = Array.isArray(state.activeQueue) ? [...state.activeQueue] : [];
  const curIdx = prevQueue.findIndex((t) => t.id === track.id);

  let savedKey = "";
  try {
    const res = await api.addDislike(safeMode, track);
    if (res?.dislikes) state.dislikes = res.dislikes;
    savedKey = res?.key || "";
  } catch (err) {
    showToast(`Не удалось скрыть трек: ${err.message}`);
    return;
  }

  const removedFromLib = await removeTrackFromLibraryQuietly(track);
  purgeDislikedFromMemory();

  const nextQueue = prevQueue.filter((t) => !isTrackDislikedClient(t));
  state.activeQueue = nextQueue;

  if (wasCurrent) {
    if (nextQueue.length > 0) {
      if (state.settings.shuffle) {
        nextTrack = nextQueue[Math.floor(Math.random() * nextQueue.length)];
      } else {
        const targetIdx = curIdx >= 0 ? Math.min(curIdx, nextQueue.length - 1) : 0;
        nextTrack = nextQueue[targetIdx];
      }
      playTrack(nextTrack, nextQueue, Boolean(track._fromMix));
    } else {
      stopAudioCompletely();
      state.currentItem = null;
      state.isPlaying = false;
      pushNowPlayingToBackend(true);
    }
  } else {
    pushNowPlayingToBackend(true);
  }

  renderApp(false);
  if (state.fullPlayerOpen) renderMobileFullPlayer();

  let msg = removedFromLib
    ? `Убрано из вашей музыки и рекомендаций: «${track.title}»`
    : `Убрано из рекомендаций: «${track.title}»`;
  if (safeMode === "artist") {
    msg = `Автор «${primaryArtist}» скрыт из рекомендаций`;
  } else if (safeMode === "similar") {
    msg = `Похожие на «${track.title}» скрыты из рекомендаций`;
  }

  showToast(
    msg,
    4500,
    savedKey
      ? {
          actionLabel: "Отменить",
          onAction: () => removeDislikeEntry(safeMode, savedKey, false),
        }
      : null
  );
}

let settingsSaveTimer = null;
function persistSettings(immediate = false) {
  applyThemeTokens();
  const save = () => api.saveSettings(state.settings).catch(() => {});
  clearTimeout(settingsSaveTimer);
  if (immediate) save();
  else settingsSaveTimer = setTimeout(save, 180);
}

// ===== Library & Track Lookup (Memoized O(1) Caches) =====
let _allTracksCache = null;
let _allTracksFp = "";
let _likedRevision = 0;
let _likedNormCache = null;
let _likedNormRev = -1;
let _likedNormMapFp = "";

function _computeTracksFp() {
  const vkPlKeys = Object.keys(state.vkPlaylistTracks);
  const provPlKeys = Object.keys(state.providerPlaylistTracks);
  const shKeys = Object.keys(state.sharedFolderTracks);
  const likedCacheKeys = Object.keys(state.likedTracksCache);
  return [
    state.localTracks.length,
    state.localTracks[0]?.id || "",
    state.vkTracks.length,
    state.vkTracks[0]?.id || "",
    state.vkTracks[state.vkTracks.length - 1]?.id || "",
    state.ymTracks.length,
    state.ymTracks[0]?.id || "",
    state.ytTracks.length,
    state.ytTracks[0]?.id || "",
    state.scTracks.length,
    state.scTracks[0]?.id || "",
    state.spTracks.length,
    state.spTracks[0]?.id || "",
    state.ymWave.length,
    state.scCharts.length,
    state.vkSearchResults.length,
    state.vkSearchResults[0]?.id || "",
    vkPlKeys.length,
    vkPlKeys.reduce((s, k) => s + (state.vkPlaylistTracks[k]?.length || 0), 0),
    provPlKeys.length,
    provPlKeys.reduce((s, k) => s + (state.providerPlaylistTracks[k]?.length || 0), 0),
    shKeys.length,
    shKeys.reduce((s, k) => s + (state.sharedFolderTracks[k]?.length || 0), 0),
    state.mixes?.date || "",
    state.mixes?.sections?.length || 0,
    state.mixes?.hero?.tracks?.length || 0,
    likedCacheKeys.length,
    state.artistView?.queryName || "",
    state.artistView?.activeSource || "",
    state.artistView?.releaseTracks?.length || 0,
  ].join("|");
}

function getAllTracksMap() {
  const fp = _computeTracksFp();
  if (_allTracksCache && _allTracksFp === fp) return _allTracksCache;
  const map = new Map();
  for (const t of state.localTracks) map.set(t.id, t);
  for (const t of state.vkTracks) map.set(t.id, t);
  for (const t of state.ymTracks) if (!map.has(t.id)) map.set(t.id, t);
  for (const t of state.ytTracks) if (!map.has(t.id)) map.set(t.id, t);
  for (const t of state.scTracks) if (!map.has(t.id)) map.set(t.id, t);
  for (const t of state.spTracks) if (!map.has(t.id)) map.set(t.id, t);
  for (const t of state.ymWave) if (!map.has(t.id)) map.set(t.id, t);
  for (const t of state.scCharts) if (!map.has(t.id)) map.set(t.id, t);
  for (const t of state.vkSearchResults) if (!map.has(t.id)) map.set(t.id, t);
  for (const list of Object.values(state.vkPlaylistTracks)) {
    for (const t of list) if (!map.has(t.id)) map.set(t.id, t);
  }
  for (const list of Object.values(state.providerPlaylistTracks)) {
    for (const t of list) if (!map.has(t.id)) map.set(t.id, t);
  }
  for (const list of Object.values(state.sharedFolderTracks)) {
    for (const t of list) if (!map.has(t.id)) map.set(t.id, t);
  }
  if (state.artistView) {
    const activePage = state.artistView.pages?.[state.artistView.activeSource];
    for (const t of activePage?.popularTracks || []) if (!map.has(t.id)) map.set(t.id, t);
    for (const t of state.artistView.releaseTracks || []) if (!map.has(t.id)) map.set(t.id, t);
  }
  if (state.mixes) {
    for (const t of state.mixes.hero?.tracks || []) if (!map.has(t.id)) map.set(t.id, t);
    for (const sec of state.mixes.sections || []) {
      for (const t of sec.tracks || []) if (!map.has(t.id)) map.set(t.id, t);
    }
    for (const t of state.mixes.similar || []) if (!map.has(t.id)) map.set(t.id, t);
  }
  for (const [id, meta] of Object.entries(state.likedTracksCache)) {
    if (!map.has(id)) map.set(id, meta);
  }
  _allTracksCache = map;
  _allTracksFp = fp;
  return map;
}

function getLikedNormIndex() {
  const map = getAllTracksMap();
  if (_likedNormCache && _likedNormRev === _likedRevision && _likedNormMapFp === _allTracksFp) {
    return _likedNormCache;
  }
  const byNorm = new Map();
  let dedupCount = 0;
  const seenKeys = new Set();
  for (const id of state.likedIds) {
    const other = map.get(id);
    if (!other) continue;
    const nk = trackNormKey(other);
    if (nk) {
      let arr = byNorm.get(nk);
      if (!arr) {
        arr = [];
        byNorm.set(nk, arr);
      }
      arr.push(id);
      if (!seenKeys.has(nk)) {
        seenKeys.add(nk);
        dedupCount++;
      }
    } else {
      dedupCount++;
    }
  }
  _likedNormCache = { byNorm, dedupCount };
  _likedNormRev = _likedRevision;
  _likedNormMapFp = _allTracksFp;
  return _likedNormCache;
}

function getAllPlaylists() {
  return [
    ...state.customPlaylists,
    ...state.vkPlaylists,
    ...state.ymPlaylists,
    ...state.ytPlaylists,
    ...state.scPlaylists,
    ...state.spPlaylists,
  ];
}

function getLikedMatchIds(track) {
  if (!track) return [];
  const matches = [];
  if (state.likedIds.has(track.id)) matches.push(track.id);
  const nk = trackNormKey(track);
  if (!nk) return matches;
  const { byNorm } = getLikedNormIndex();
  const group = byNorm.get(nk);
  if (group) {
    for (const id of group) {
      if (id !== track.id) matches.push(id);
    }
  }
  return matches;
}

function isTrackLiked(track) {
  if (!track) return false;
  if (state.likedIds.has(track.id)) return true;
  const nk = trackNormKey(track);
  if (!nk) return false;
  return getLikedNormIndex().byNorm.has(nk);
}

function getDeduplicatedLikedCount() {
  return getLikedNormIndex().dedupCount;
}

function getDisplayedTracks() {
  if (state.activeMixView) {
    return state.activeMixView.tracks || [];
  }
  let list = [];
  if (state.activePlaylistId) {
    const customPl = state.customPlaylists.find((p) => p.id === state.activePlaylistId);
    const vkPl = state.vkPlaylists.find((p) => p.id === state.activePlaylistId);
    const provPl = [...state.ymPlaylists, ...state.ytPlaylists, ...state.scPlaylists, ...state.spPlaylists].find((p) => p.id === state.activePlaylistId);
    if (customPl) {
      if (customPl.source === "shared") {
        list = state.sharedFolderTracks[customPl.id] || [];
      } else {
        const map = getAllTracksMap();
        list = dedupeTracks((customPl.trackIds || []).map((id) => map.get(id)).filter(Boolean));
      }
    } else if (vkPl) {
      list = dedupeTracks(state.vkPlaylistTracks[vkPl.id] || []);
    } else if (provPl) {
      list = dedupeTracks(state.providerPlaylistTracks[provPl.id] || []);
    }
  } else {
    if (state.filter === "liked") {
      const map = getAllTracksMap();
      list = dedupeTracks([...state.likedIds].map((id) => map.get(id)).filter(Boolean));
    } else if (state.filter === "vk") {
      list = dedupeTracks(state.vkTracks);
    } else if (state.filter === "yandex") {
      list = dedupeTracks(state.ymTracks);
    } else if (state.filter === "youtube") {
      list = dedupeTracks(state.ytTracks);
    } else if (state.filter === "soundcloud") {
      list = dedupeTracks(state.scTracks);
    } else if (state.filter === "spotify") {
      list = dedupeTracks(state.spTracks);
    } else if (state.filter === "local") {
      list = dedupeTracks(state.localTracks);
    } else {
      list = getAllLibraryTracks();
    }
  }
  const q = state.searchQuery.trim().toLowerCase();
  if (q && state.tab === "library") {
    list = list.filter(
      (t) =>
        (t.title || "").toLowerCase().includes(q) ||
        (t.artist || "").toLowerCase().includes(q) ||
        (t.album || "").toLowerCase().includes(q)
    );
  }
  return list;
}

// ===== Audio Engine (Native iOS AVPlayer + MP3 + Offline HLS .m3u8) & Native HUD Sync =====
const audioEl = document.getElementById("audioEngine");
let activeHls = null;
let audioLoadSeq = 0;
let isTransitioningTrack = false;
let upcomingShuffleTrackId = null;
let lastPrefetchedTrackId = "";
let resumeWatchdogTimer = null;
let nativeIosLoadedId = "";
let nativeIosRadioFallbackTried = false;
const preloadedCoverUrls = new Set();

function isNativeIosAudio() {
  return window.__RUZTUNE_PLATFORM__?.os === "ios" && Boolean(window.webkit?.messageHandlers?.ruztuneAudio);
}

function sendNativeIosAudio(payload) {
  try {
    window.webkit?.messageHandlers?.ruztuneAudio?.postMessage(payload);
    return true;
  } catch {
    return false;
  }
}

function isAudioPaused() {
  return isNativeIosAudio() ? !state.isPlaying : audioEl.paused;
}

function getCurrentPlaybackTime() {
  if (isNativeIosAudio()) return Number(state.currentTime || 0);
  return Number(audioEl.currentTime || state.currentTime || 0);
}

function stopAudioCompletely() {
  detachHls();
  nativeIosLoadedId = "";
  if (isNativeIosAudio()) sendNativeIosAudio({ action: "stop" });
  audioEl.pause();
  audioEl.src = "";
}

function preloadCoverImage(url) {
  if (!url || preloadedCoverUrls.has(url)) return;
  if (preloadedCoverUrls.size > 60) preloadedCoverUrls.clear();
  preloadedCoverUrls.add(url);
  const img = new Image();
  img.referrerPolicy = "no-referrer";
  img.src = url;
}

function peekNextTrack(listArg = null) {
  const list = listArg || (state.activeQueue.length > 0 ? state.activeQueue : getDisplayedTracks());
  if (!list || list.length === 0) return null;
  if (state.playForwardStack.length > 0) {
    const top = state.playForwardStack[state.playForwardStack.length - 1];
    if (top?.track) return top.track;
  }
  const curIdx = list.findIndex((t) => t.id === state.currentItem?.id);
  if (state.settings.shuffle && list.length > 1) {
    if (upcomingShuffleTrackId) {
      const existing = list.find((t) => t.id === upcomingShuffleTrackId && t.id !== state.currentItem?.id);
      if (existing) return existing;
    }
    const recentIds = new Set(state.playHistory.slice(-Math.min(10, list.length - 1)).map((h) => h.track.id));
    if (state.currentItem?.id) recentIds.add(state.currentItem.id);
    const candidates = [];
    for (let i = 0; i < list.length; i++) {
      if (i !== curIdx && !recentIds.has(list[i].id)) candidates.push(list[i]);
    }
    const pool = candidates.length > 0 ? candidates : list.filter((_, i) => i !== curIdx);
    const chosen = pool[Math.floor(Math.random() * pool.length)] || null;
    upcomingShuffleTrackId = chosen?.id || null;
    return chosen;
  }
  upcomingShuffleTrackId = null;
  const nextIdx = curIdx + 1;
  if (nextIdx >= list.length) {
    return list[0] || null;
  }
  return list[nextIdx] || null;
}

function canPlayOggVorbis() {
  try {
    const res = audioEl.canPlayType('audio/ogg; codecs="vorbis"');
    return res === "probably" || res === "maybe";
  } catch {
    return false;
  }
}

function resolvePlayableTrackUrl(track) {
  let url = String(track?.url || "");
  if (!url) return "";
  if (track?.source === "spotify" && url.startsWith("/api/spotify/stream") && !canPlayOggVorbis()) {
    if (!url.includes("fmt=wav")) url += (url.includes("?") ? "&" : "?") + "fmt=wav";
  }
  return url;
}

function prefetchUpcomingTracks(force = false) {
  const cur = state.currentItem;
  if (!cur || cur.isRadio) return;
  const next = peekNextTrack();
  if (!next || !next.url || next.id === cur.id) return;
  const key = `${next.id}|${next.url}`;
  if (!force && lastPrefetchedTrackId === key) return;
  lastPrefetchedTrackId = key;
  if (next.source !== "spotify") {
    api.prefetchTrack(next.url, next.cover || "").catch(() => {});
  }
  if (next.cover) preloadCoverImage(next.cover);
}

function detachHls() {
  if (activeHls) {
    try { activeHls.destroy(); } catch {}
    activeHls = null;
  }
}

function isHlsStream(url, rawUrl = "") {
  const s1 = String(url || "");
  const s2 = String(rawUrl || "");
  return (
    /\.m3u8(\?|$)/i.test(s2) ||
    /\.m3u8(\?|$)/i.test(s1) ||
    /%2em3u8/i.test(s1) ||
    /[?&]hls=1(&|$)/i.test(s1)
  );
}

function canPlayNativeHls() {
  try {
    const res = audioEl.canPlayType("application/vnd.apple.mpegurl");
    return res === "probably" || res === "maybe";
  } catch {
    return false;
  }
}

function needsHlsJs(url, rawUrl = "", forceHls = false) {
  return (
    (forceHls || isHlsStream(url, rawUrl)) &&
    !canPlayNativeHls() &&
    typeof window.Hls === "function" &&
    window.Hls.isSupported()
  );
}

function prepareAudioSource(url, rawUrl = "", startAt = 0, forceHls = false) {
  const seq = ++audioLoadSeq;
  detachHls();
  if (!url) return Promise.reject(new Error("Empty audio URL"));

  if (needsHlsJs(url, rawUrl, forceHls)) {
    return new Promise((resolve, reject) => {
      let settled = false;
      const done = (ok, err) => {
        if (settled) return;
        settled = true;
        if (ok) resolve(seq);
        else reject(err || new Error("HLS load failed"));
      };
      const hls = new window.Hls({
        enableWorker: false,
        lowLatencyMode: false,
        startFragPrefetch: true,
        maxBufferLength: 30,
        maxMaxBufferLength: 60,
        backBufferLength: 30,
        startPosition: startAt > 0 ? startAt : -1,
      });
      activeHls = hls;
      const timer = setTimeout(() => done(false, new Error("HLS timeout")), 15000);
      hls.on(window.Hls.Events.MANIFEST_PARSED, () => {
        clearTimeout(timer);
        if (seq !== audioLoadSeq) {
          try { hls.destroy(); } catch {}
          done(false, new Error("Superseded"));
          return;
        }
        done(true);
      });
      hls.on(window.Hls.Events.ERROR, (_, data) => {
        if (!data?.fatal) return;
        if (data.type === window.Hls.ErrorTypes.MEDIA_ERROR) {
          try { hls.recoverMediaError(); return; } catch {}
        }
        clearTimeout(timer);
        if (activeHls === hls) detachHls();
        done(false, new Error(data.details || "HLS fatal error"));
      });
      hls.attachMedia(audioEl);
      hls.loadSource(url);
    });
  }

  audioEl.src = url;
  if (startAt > 0) {
    audioEl.addEventListener(
      "loadedmetadata",
      () => {
        if (seq === audioLoadSeq) {
          try { audioEl.currentTime = startAt; } catch {}
        }
      },
      { once: true }
    );
  }
  return Promise.resolve(seq);
}

let mediaSessionBound = false;
let lastMediaSessionKey = "";

function syncWebMediaSession(cur) {
  // On native Android/iOS, MediaPlaybackService / MPRemoteCommandCenter owns OS media & headphone controls.
  // Registering a competing Chromium WebView MediaSession breaks Bluetooth headphone play/pause resume.
  if (window.__RUZTUNE_PLATFORM__?.mobile) return;
  if (typeof navigator === "undefined" || !("mediaSession" in navigator)) return;
  try {
    if (!mediaSessionBound) {
      mediaSessionBound = true;
      navigator.mediaSession.setActionHandler("play", () => resumePlayback(true));
      navigator.mediaSession.setActionHandler("pause", () => pausePlayback(true));
      navigator.mediaSession.setActionHandler("stop", () => pausePlayback(true));
      navigator.mediaSession.setActionHandler("previoustrack", () => playPrev(true));
      navigator.mediaSession.setActionHandler("nexttrack", () => playNext(false));
      try {
        navigator.mediaSession.setActionHandler("seekto", (details) => {
          if (details && Number.isFinite(details.seekTime)) seekToPosition(details.seekTime);
        });
      } catch {}
    }
    navigator.mediaSession.playbackState = cur ? (state.isPlaying ? "playing" : "paused") : "none";
    if (typeof navigator.mediaSession.setPositionState === "function") {
      try {
        if (cur && !cur.isRadio && state.duration > 0) {
          navigator.mediaSession.setPositionState({
            duration: state.duration,
            playbackRate: audioEl.playbackRate || 1,
            position: Math.max(0, Math.min(state.currentTime || 0, state.duration)),
          });
        } else {
          navigator.mediaSession.setPositionState(null);
        }
      } catch {}
    }
    const coverRaw = (cur?.cover || "").trim();
    const key = `${cur?.id || ""}|${cur?.title || ""}|${cur?.artist || ""}|${coverRaw}`;
    if (key === lastMediaSessionKey) return;
    lastMediaSessionKey = key;
    if (!cur) {
      navigator.mediaSession.metadata = null;
      return;
    }
    let artwork = [];
    if (coverRaw) {
      const artSrc = /^https?:\/\//i.test(coverRaw)
        ? new URL(`/api/cover-proxy?url=${encodeURIComponent(coverRaw)}`, window.location.origin).href
        : new URL(coverRaw, window.location.origin).href;
      artwork = [{ src: artSrc, sizes: "512x512" }];
    }
    navigator.mediaSession.metadata = new MediaMetadata({
      title: cur.title || "RuzTune",
      artist: cur.artist || "",
      album: cur.album || "",
      artwork,
    });
  } catch {}
}

function pushNowPlayingToBackend(force = false) {
  const now = Date.now();
  if (!force && now - lastHudSyncAt < 850) return;
  lastHudSyncAt = now;
  const cur = state.currentItem;
  syncWebMediaSession(cur);
  const canToggle = Boolean(cur && !cur.isRadio && canToggleTrackInProvider(cur));
  const inLib = Boolean(canToggle && findInProviderLibrary(cur));
  api.syncNowPlaying({
    id: cur?.id || "",
    title: cur?.title || "RuzTune",
    artist: cur?.artist || "Ожидание трека",
    album: cur?.album || "",
    cover: cur?.cover || null,
    accent: getEffectiveAccent(),
    theme: state.settings.theme,
    isPlaying: state.isPlaying,
    isRadio: Boolean(cur?.isRadio),
    currentTime: state.currentTime,
    duration: state.duration,
    vkOwnerId: cur?.vkOwnerId ?? (canToggle ? 1 : null),
    vkAudioId: cur?.vkAudioId ?? (canToggle ? 1 : null),
    inVkLibrary: inLib,
    vkConnected: canToggle,
    shuffle: Boolean(state.settings.shuffle),
    repeat: state.settings.repeat || "off",
  }).catch(() => {});
}

function playTrack(track, queueList = null, fromMix = false, opts = {}) {
  if (!track || !track.url) {
    showToast("У этого трека нет доступного аудиопотока");
    return;
  }
  clearTimeout(resumeWatchdogTimer);
  const nav = opts.nav || "normal";
  const prevItem = state.currentItem;
  const prevQueue = state.activeQueue;
  const same = prevItem && !prevItem.isRadio && prevItem.id === track.id;

  if (!same && prevItem && !prevItem.isRadio) {
    const entry = {
      track: { ...prevItem },
      queue: Array.isArray(prevQueue) && prevQueue.length > 0 ? prevQueue : [],
      fromMix: Boolean(prevItem._fromMix),
    };
    if (nav === "prev") {
      const topFwd = state.playForwardStack[state.playForwardStack.length - 1];
      if (!topFwd || topFwd.track.id !== entry.track.id) {
        state.playForwardStack.push(entry);
        if (state.playForwardStack.length > 100) state.playForwardStack.shift();
      }
    } else {
      const topHist = state.playHistory[state.playHistory.length - 1];
      if (!topHist || topHist.track.id !== entry.track.id) {
        state.playHistory.push(entry);
        if (state.playHistory.length > 200) state.playHistory.shift();
      }
      if (nav === "normal") state.playForwardStack = [];
    }
  } else if (!same && nav === "normal") {
    state.playForwardStack = [];
  }

  if (Array.isArray(queueList) && queueList.length > 0) state.activeQueue = queueList;
  else if (state.activeQueue.length === 0) state.activeQueue = getDisplayedTracks();

  if (upcomingShuffleTrackId === track.id || nav === "normal") {
    upcomingShuffleTrackId = null;
  }
  lastPrefetchedTrackId = "";

  state.currentItem = { ...track, isRadio: false, _fromMix: Boolean(fromMix) };
  state.isPlaying = true;
  if (!same) {
    state.currentTime = 0;
    state.duration = track.duration || 0;
  }
  if (fromMix) {
    api.markMixPlayed(track.id).catch(() => {});
  }
  applyEqSettings();
  applyPlaybackRate();
  cancelVolumeFade();
  const targetVol = state.muted ? 0 : state.settings.volume;
  audioEl.volume = targetVol;

  // Update UI, OS widget & cover immediately at 0ms — zero lag and zero pause flash!
  isTransitioningTrack = !same;
  pushNowPlayingToBackend(true);
  syncDynamicAccentForCurrentItem();
  updatePlaybackUIOnly({ skipFullPlayer: Boolean(opts.deferFullPlayerRender) });
  if (!same) onTrackChangedForLyrics(track);

  const playableUrl = resolvePlayableTrackUrl(track);
  const rawUrl = track.rawUrl || "";

  // Native iOS AVPlayer engine (lives in the same process as AVAudioSession & Lockscreen!)
  if (isNativeIosAudio()) {
    const seq = ++audioLoadSeq;
    detachHls();
    audioEl.pause();
    if (same && nativeIosLoadedId === track.id) {
      sendNativeIosAudio({ action: "play" });
    } else {
      nativeIosLoadedId = track.id;
      nativeIosRadioFallbackTried = false;
      sendNativeIosAudio({
        action: "load",
        url: playableUrl,
        seq,
        autoplay: true,
        volume: targetVol,
        rate: Number(state.settings.playbackRate) || 1,
        isRadio: false,
      });
    }
    prefetchUpcomingTracks(true);
    return;
  }

  const useHlsNow = !same && needsHlsJs(playableUrl, rawUrl, false);

  const onStarted = (seq) => {
    if (seq !== audioLoadSeq) return;
    isTransitioningTrack = false;
    state.isPlaying = true;
    audioEl.volume = targetVol;
    pushNowPlayingToBackend(true);
    // Immediately warm the next track & cover into Rust RAM for instant zero-gap transitions
    prefetchUpcomingTracks(true);
  };

  const onFailed = (err, mySeq, triedHlsFallback = false) => {
    if (err?.message === "Superseded" || mySeq !== audioLoadSeq) return;
    // If a non-native-HLS browser failed on SoundCloud/VK because the stream turned out to be HLS .m3u8, retry once via Hls.js
    if (
      !triedHlsFallback &&
      !canPlayNativeHls() &&
      typeof window.Hls === "function" &&
      window.Hls.isSupported() &&
      (track.source === "soundcloud" || track.source === "vk")
    ) {
      const fbSeq = audioLoadSeq + 1;
      prepareAudioSource(playableUrl, rawUrl, 0, true)
        .then((seq) => {
          if (seq !== audioLoadSeq) return;
          return audioEl.play().then(() => onStarted(seq));
        })
        .catch((fbErr) => onFailed(fbErr, fbSeq, true));
      return;
    }
    isTransitioningTrack = false;
    state.isPlaying = false;
    audioEl.volume = targetVol;
    pushNowPlayingToBackend(true);
    showToast("Не удалось воспроизвести трек");
    updatePlaybackUIOnly();
  };

  if (same) {
    const seq = audioLoadSeq;
    audioEl.play().then(() => onStarted(seq)).catch((err) => onFailed(err, seq, true));
  } else if (!useHlsNow) {
    // Synchronous src assignment + play() keeps user-gesture activation intact on iOS & macOS WKWebView!
    const seq = ++audioLoadSeq;
    detachHls();
    audioEl.src = playableUrl;
    audioEl.play().then(() => onStarted(seq)).catch((err) => onFailed(err, seq, false));
  } else {
    const mySeq = audioLoadSeq + 1;
    prepareAudioSource(playableUrl, rawUrl, 0, false)
      .then((seq) => {
        if (seq !== audioLoadSeq) return;
        return audioEl.play().then(() => onStarted(seq));
      })
      .catch((err) => onFailed(err, mySeq, true));
  }
}

function playRadioStation(station) {
  if (!station || !station.url) return;
  clearTimeout(resumeWatchdogTimer);
  const same = state.currentItem?.isRadio && state.currentItem.id === station.id;
  if (same && !isAudioPaused()) {
    pausePlayback(true);
    return;
  }
  state.currentItem = {
    id: station.id,
    title: station.name,
    artist: station.tags || "Онлайн-радио",
    cover: station.favicon || null,
    accent: station.accent || "linear-gradient(135deg, #2563eb, #0f172a)",
    url: station.url,
    isRadio: true,
  };
  state.currentTime = 0;
  state.duration = 0;
  state.isPlaying = true;
  isTransitioningTrack = true;
  pushNowPlayingToBackend(true);
  syncDynamicAccentForCurrentItem();
  updatePlaybackUIOnly();

  if (isNativeIosAudio()) {
    const seq = ++audioLoadSeq;
    detachHls();
    audioEl.pause();
    nativeIosLoadedId = station.id;
    nativeIosRadioFallbackTried = false;
    sendNativeIosAudio({
      action: "load",
      url: station.url,
      seq,
      autoplay: true,
      volume: state.muted ? 0 : state.settings.volume,
      rate: 1,
      isRadio: true,
    });
    return;
  }

  const tryPlay = (src, fallback = false) => {
    prepareAudioSource(src, station.url, 0)
      .then((seq) => {
        if (seq !== audioLoadSeq) return;
        applyEqSettings();
        audioEl.playbackRate = 1;
        return audioEl.play().then(() => {
          if (seq !== audioLoadSeq) return;
          isTransitioningTrack = false;
          state.isPlaying = true;
          pushNowPlayingToBackend(true);
          showToast(`В эфире: ${station.name}`);
          updatePlaybackUIOnly();
        });
      })
      .catch((err) => {
        if (err?.message === "Superseded") return;
        if (!fallback) tryPlay(`/api/radio/stream?url=${encodeURIComponent(station.url)}`, true);
        else {
          isTransitioningTrack = false;
          state.isPlaying = false;
          pushNowPlayingToBackend(true);
          showToast(`Станция «${station.name}» недоступна`);
          updatePlaybackUIOnly();
        }
      });
  };
  const proxied = `/api/radio/stream?url=${encodeURIComponent(station.url)}`;
  if (state.settings.eq?.enabled || eqAudioCtx) tryPlay(proxied, true);
  else tryPlay(station.url, false);
}

function pausePlayback(immediate = false) {
  clearTimeout(resumeWatchdogTimer);
  isTransitioningTrack = false;
  cancelVolumeFade();
  const targetVol = state.muted ? 0 : state.settings.volume;
  state.isPlaying = false;
  if (isNativeIosAudio()) {
    sendNativeIosAudio({ action: "pause" });
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
    return;
  }
  if (immediate || !state.settings.smoothFade || document.hidden || audioEl.paused) {
    audioEl.pause();
    audioEl.volume = targetVol;
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
    return;
  }
  fadeAudioVolume(audioEl.volume, 0, 150, () => {
    audioEl.pause();
    audioEl.volume = targetVol;
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
  });
}

function resumePlayback(immediate = false) {
  if (!state.currentItem) {
    const list = getDisplayedTracks();
    if (list.length > 0) playTrack(list[0], list);
    else showToast("Выберите трек, микс или радиостанцию");
    return;
  }
  clearTimeout(resumeWatchdogTimer);
  cancelVolumeFade();
  const targetVol = state.muted ? 0 : state.settings.volume;
  if (isNativeIosAudio()) {
    state.isPlaying = true;
    if (nativeIosLoadedId === state.currentItem.id) {
      sendNativeIosAudio({ action: "play" });
    } else {
      const seq = ++audioLoadSeq;
      const url = state.currentItem.isRadio
        ? state.currentItem.url
        : resolvePlayableTrackUrl(state.currentItem);
      nativeIosLoadedId = state.currentItem.id;
      sendNativeIosAudio({
        action: "load",
        url,
        seq,
        autoplay: true,
        startAt: state.currentItem.isRadio ? 0 : Number(state.currentTime || 0),
        volume: targetVol,
        rate: state.currentItem.isRadio ? 1 : Number(state.settings.playbackRate) || 1,
        isRadio: Boolean(state.currentItem.isRadio),
      });
    }
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
    return;
  }
  if (eqAudioCtx && eqAudioCtx.state === "suspended") {
    eqAudioCtx.resume().catch(() => {});
  }
  applyEqSettings();
  applyPlaybackRate();
  const shouldFade = Boolean(!immediate && state.settings.smoothFade && !document.hidden);
  audioEl.volume = shouldFade ? Math.min(targetVol, 0.15) : targetVol;
  state.isPlaying = true;
  updatePlaybackUIOnly();

  const onPlayed = () => {
    isTransitioningTrack = false;
    state.isPlaying = true;
    if (shouldFade) fadeAudioVolume(audioEl.volume, targetVol, 180);
    else audioEl.volume = targetVol;
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
    prefetchUpcomingTracks(false);
  };

  const recoverStream = () => {
    if (!state.currentItem?.url) {
      isTransitioningTrack = false;
      state.isPlaying = false;
      audioEl.volume = targetVol;
      pushNowPlayingToBackend(true);
      updatePlaybackUIOnly();
      return;
    }
    const savedPos = state.currentItem.isRadio ? 0 : (state.currentTime || 0);
    const recoverUrl = state.currentItem.isRadio
      ? state.currentItem.url
      : resolvePlayableTrackUrl(state.currentItem);
    isTransitioningTrack = true;
    prepareAudioSource(recoverUrl, state.currentItem.rawUrl || "", savedPos)
      .then((seq) => {
        if (seq !== audioLoadSeq) return;
        audioEl.volume = targetVol;
        return audioEl.play().then(onPlayed);
      })
      .catch(() => {
        isTransitioningTrack = false;
        state.isPlaying = false;
        audioEl.volume = targetVol;
        pushNowPlayingToBackend(true);
        updatePlaybackUIOnly();
      });
  };

  const hasValidSrc = Boolean(audioEl.src || activeHls);
  if (!hasValidSrc) {
    recoverStream();
    return;
  }

  audioEl.play().then(onPlayed).catch(recoverStream);

  // Screen-off headphone resume watchdog: if OS/WebView silently stalled audio after Doze,
  // re-attach the stream at savedPos so Bluetooth play buttons NEVER drop unpause!
  if (immediate || document.hidden) {
    const resumeItemId = state.currentItem.id;
    resumeWatchdogTimer = setTimeout(() => {
      if (state.isPlaying && state.currentItem?.id === resumeItemId && audioEl.paused) {
        recoverStream();
      }
    }, 360);
  }
}

function seekToPosition(position) {
  if (!Number.isFinite(position) || state.currentItem?.isRadio) return;
  const dur = !isNativeIosAudio() && Number.isFinite(audioEl.duration) && audioEl.duration > 0 ? audioEl.duration : state.duration;
  if (!(dur > 0)) return;
  const clamped = Math.max(0, Math.min(position, dur));
  if (isNativeIosAudio()) {
    sendNativeIosAudio({ action: "seek", time: clamped });
  } else {
    audioEl.currentTime = clamped;
  }
  state.currentTime = clamped;
  pushNowPlayingToBackend(true);
}

function togglePlayPause(immediate = false) {
  if (!state.currentItem) {
    resumePlayback(immediate);
    return;
  }
  if (isAudioPaused() || !state.isPlaying) resumePlayback(immediate);
  else pausePlayback(immediate);
}

function playNext(auto = false, opts = {}) {
  if (state.currentItem?.isRadio) {
    const idx = state.radioStations.findIndex((s) => s.id === state.currentItem.id);
    if (state.radioStations.length > 0) playRadioStation(state.radioStations[(idx + 1) % state.radioStations.length]);
    return;
  }
  if (auto && state.settings.repeat === "one") {
    if (isNativeIosAudio()) {
      state.currentTime = 0;
      sendNativeIosAudio({ action: "seek", time: 0 });
      sendNativeIosAudio({ action: "play" });
    } else {
      audioEl.currentTime = 0;
      audioEl.play().catch(() => {});
    }
    return;
  }
  if (state.playForwardStack.length > 0) {
    const nextEntry = state.playForwardStack.pop();
    if (nextEntry?.track) {
      playTrack(nextEntry.track, nextEntry.queue?.length ? nextEntry.queue : null, nextEntry.fromMix, { ...opts, nav: "forward" });
      return;
    }
  }
  const list = state.activeQueue.length > 0 ? state.activeQueue : getDisplayedTracks();
  if (list.length === 0) return;
  const curIdx = list.findIndex((t) => t.id === state.currentItem?.id);
  if (!state.settings.shuffle && curIdx + 1 >= list.length && auto && state.settings.repeat === "off") {
    isTransitioningTrack = false;
    state.isPlaying = false;
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
    return;
  }
  const nextTrack = peekNextTrack(list);
  upcomingShuffleTrackId = null;
  if (!nextTrack) return;
  playTrack(nextTrack, list, Boolean(state.activeMixView), { ...opts, nav: "next" });
}

function playPrev(forcePrev = false, opts = {}) {
  if (state.currentItem?.isRadio) {
    const idx = state.radioStations.findIndex((s) => s.id === state.currentItem.id);
    if (state.radioStations.length > 0) playRadioStation(state.radioStations[(idx - 1 + state.radioStations.length) % state.radioStations.length]);
    return;
  }
  // Always return to the actual previously listened track when history exists (crucial for shuffle & cross-list listening!)
  if (state.playHistory.length > 0) {
    const prevEntry = state.playHistory.pop();
    if (prevEntry?.track) {
      playTrack(prevEntry.track, prevEntry.queue?.length ? prevEntry.queue : null, prevEntry.fromMix, { ...opts, nav: "prev" });
      return;
    }
  }
  const list = state.activeQueue.length > 0 ? state.activeQueue : getDisplayedTracks();
  if (list.length === 0) return;
  if (!forcePrev && getCurrentPlaybackTime() > 3) {
    seekToPosition(0);
    return;
  }
  const curIdx = list.findIndex((t) => t.id === state.currentItem?.id);
  const prevIdx = curIdx <= 0 ? list.length - 1 : curIdx - 1;
  playTrack(list[prevIdx], list, Boolean(state.activeMixView), { ...opts, nav: "prev" });
}

audioEl.addEventListener("play", () => {
  if (state.currentItem && !state.isPlaying) {
    state.isPlaying = true;
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
  }
});

audioEl.addEventListener("pause", () => {
  // Never emit a bogus pause flash or drop Android WakeLock mid-track transition!
  if (isTransitioningTrack) return;
  if (!audioEl.ended && state.isPlaying) {
    state.isPlaying = false;
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
  }
});

audioEl.addEventListener("timeupdate", () => {
  if (state.currentItem?.isRadio) return;
  state.currentTime = audioEl.currentTime;
  if (Number.isFinite(audioEl.duration) && audioEl.duration > 0) state.duration = audioEl.duration;
  const pct = state.duration > 0 ? (state.currentTime / state.duration) * 100 : 0;
  const seek = document.getElementById("seekSlider");
  const curEl = document.getElementById("timeCurrent");
  const durEl = document.getElementById("timeDuration");
  if (seek && state.duration > 0) {
    seek.value = String(pct);
    seek.style.background = `linear-gradient(90deg, var(--accent) ${pct}%, var(--bg-hover) ${pct}%)`;
  }
  if (curEl) curEl.textContent = formatTime(state.currentTime);
  if (durEl && state.duration > 0) durEl.textContent = formatTime(state.duration);
  const miniProg = document.getElementById("miniProgressFill");
  if (miniProg && state.duration > 0) miniProg.style.width = `${pct}%`;
  if (state.fullPlayerOpen && !state.fullPlayerSeeking) {
    const mfpSeek = document.getElementById("mfpSeekSlider");
    const mfpCur = document.getElementById("mfpTimeCurrent");
    const mfpRem = document.getElementById("mfpTimeRemain");
    if (mfpSeek && state.duration > 0) {
      mfpSeek.value = String(pct);
      mfpSeek.style.background = `linear-gradient(90deg, var(--accent) ${pct}%, var(--border-strong) ${pct}%)`;
    }
    if (mfpCur) mfpCur.textContent = formatTime(state.currentTime);
    if (mfpRem && state.duration > 0) mfpRem.textContent = `-${formatTime(Math.max(0, state.duration - state.currentTime))}`;

    const shSeek = document.getElementById("mfpSheetSeekSlider");
    const shCur = document.getElementById("mfpSheetTimeCurrent");
    const shRem = document.getElementById("mfpSheetTimeRemain");
    if (shSeek && state.duration > 0) {
      shSeek.value = String(pct);
      shSeek.style.background = `linear-gradient(90deg, var(--accent) ${pct}%, var(--border-strong) ${pct}%)`;
    }
    if (shCur) shCur.textContent = formatTime(state.currentTime);
    if (shRem && state.duration > 0) shRem.textContent = `-${formatTime(Math.max(0, state.duration - state.currentTime))}`;
  }
  syncLyricsPlayback(false);
  const hudProg = document.getElementById("hudProgressFill");
  if (hudProg && state.duration > 0) hudProg.style.width = `${pct}%`;
  // Pre-warm track N+1 & its cover ~18 seconds before end for instant mobile transition!
  if (state.duration > 10 && state.duration - state.currentTime <= 18) {
    prefetchUpcomingTracks(false);
  }
  pushNowPlayingToBackend(false);
});

audioEl.addEventListener("loadedmetadata", () => {
  if (state.currentItem?.isRadio) return;
  if (Number.isFinite(audioEl.duration) && audioEl.duration > 0) {
    state.duration = audioEl.duration;
    if (state.currentItem?.source === "local" && !state.currentItem.duration) {
      const dur = Math.round(audioEl.duration);
      state.currentItem.duration = dur;
      const loc = state.localTracks.find((t) => t.id === state.currentItem.id);
      if (loc) loc.duration = dur;
      api.updateLocalDuration(state.currentItem.id, dur).catch(() => {});
    }
    const durEl = document.getElementById("timeDuration");
    if (durEl) durEl.textContent = formatTime(state.duration);
  }
});

audioEl.addEventListener("ended", () => playNext(true));

// Shared UI scrubber update helper (used by both Web <audio> and Native iOS AVPlayer)
function applyTimeUpdateToUi() {
  if (state.currentItem?.isRadio) return;
  const pct = state.duration > 0 ? Math.max(0, Math.min(100, (state.currentTime / state.duration) * 100)) : 0;
  const seek = document.getElementById("seekSlider");
  const curEl = document.getElementById("timeCurrent");
  const durEl = document.getElementById("timeDuration");
  if (seek && state.duration > 0) {
    seek.value = String(pct);
    seek.style.background = `linear-gradient(90deg, var(--accent) ${pct}%, var(--bg-hover) ${pct}%)`;
  }
  if (curEl) curEl.textContent = formatTime(state.currentTime);
  if (durEl && state.duration > 0) durEl.textContent = formatTime(state.duration);
  const miniProg = document.getElementById("miniProgressFill");
  if (miniProg && state.duration > 0) miniProg.style.width = `${pct}%`;
  if (state.fullPlayerOpen && !state.fullPlayerSeeking) {
    const mfpSeek = document.getElementById("mfpSeekSlider");
    const mfpCur = document.getElementById("mfpTimeCurrent");
    const mfpRem = document.getElementById("mfpTimeRemain");
    if (mfpSeek && state.duration > 0) {
      mfpSeek.value = String(pct);
      mfpSeek.style.background = `linear-gradient(90deg, var(--accent) ${pct}%, var(--border-strong) ${pct}%)`;
    }
    if (mfpCur) mfpCur.textContent = formatTime(state.currentTime);
    if (mfpRem && state.duration > 0) mfpRem.textContent = `-${formatTime(Math.max(0, state.duration - state.currentTime))}`;

    const shSeek = document.getElementById("mfpSheetSeekSlider");
    const shCur = document.getElementById("mfpSheetTimeCurrent");
    const shRem = document.getElementById("mfpSheetTimeRemain");
    if (shSeek && state.duration > 0) {
      shSeek.value = String(pct);
      shSeek.style.background = `linear-gradient(90deg, var(--accent) ${pct}%, var(--border-strong) ${pct}%)`;
    }
    if (shCur) shCur.textContent = formatTime(state.currentTime);
    if (shRem && state.duration > 0) shRem.textContent = `-${formatTime(Math.max(0, state.duration - state.currentTime))}`;
  }
  syncLyricsPlayback(false);
  const hudProg = document.getElementById("hudProgressFill");
  if (hudProg && state.duration > 0) hudProg.style.width = `${pct}%`;
  if (state.duration > 10 && state.duration - state.currentTime <= 18) {
    prefetchUpcomingTracks(false);
  }
  pushNowPlayingToBackend(false);
}

// Native iOS AVPlayer events (Player.swift -> JS)
window.addEventListener("ruztune-native-audio", (e) => {
  const d = e.detail || {};
  if (Number.isFinite(d.seq) && d.seq > 0 && d.seq !== audioLoadSeq) return;
  const ev = d.type || d.event;
  if (ev === "loadedmetadata") {
    if (!state.currentItem?.isRadio && Number.isFinite(d.duration) && d.duration > 0) {
      state.duration = d.duration;
      if (state.currentItem?.source === "local" && !state.currentItem.duration) {
        const dur = Math.round(d.duration);
        state.currentItem.duration = dur;
        const loc = state.localTracks.find((t) => t.id === state.currentItem.id);
        if (loc) loc.duration = dur;
        api.updateLocalDuration(state.currentItem.id, dur).catch(() => {});
      }
      applyTimeUpdateToUi();
    }
  } else if (ev === "timeupdate") {
    if (Number.isFinite(d.currentTime) && d.currentTime >= 0) state.currentTime = d.currentTime;
    if (Number.isFinite(d.duration) && d.duration > 0) state.duration = d.duration;
    applyTimeUpdateToUi();
  } else if (ev === "play") {
    isTransitioningTrack = false;
    if (!state.isPlaying) {
      state.isPlaying = true;
      pushNowPlayingToBackend(true);
      updatePlaybackUIOnly();
    }
    if (state.currentItem?.isRadio && !state.currentItem._radioToasted) {
      state.currentItem._radioToasted = true;
      showToast(`В эфире: ${state.currentItem.title}`);
    }
  } else if (ev === "pause") {
    if (isTransitioningTrack) return;
    if (state.isPlaying) {
      state.isPlaying = false;
      pushNowPlayingToBackend(true);
      updatePlaybackUIOnly();
    }
  } else if (ev === "ended") {
    isTransitioningTrack = false;
    playNext(true);
  } else if (ev === "error") {
    if (state.currentItem?.isRadio && !nativeIosRadioFallbackTried) {
      nativeIosRadioFallbackTried = true;
      const proxied = `/api/radio/stream?url=${encodeURIComponent(state.currentItem.url)}`;
      const seq = ++audioLoadSeq;
      sendNativeIosAudio({
        action: "load",
        url: proxied,
        seq,
        autoplay: true,
        volume: state.muted ? 0 : state.settings.volume,
        rate: 1,
        isRadio: true,
      });
      return;
    }
    isTransitioningTrack = false;
    state.isPlaying = false;
    pushNowPlayingToBackend(true);
    showToast(state.currentItem?.isRadio ? `Станция «${state.currentItem.title}» недоступна` : "Не удалось воспроизвести трек");
    updatePlaybackUIOnly();
  }
});

// ===== Download Track (Desktop, Android MediaStore, iOS Share Sheet & Web) =====
async function downloadTrackToPC(track) {
  if (!track || !track.url) {
    showToast("Нет ссылки для скачивания этого трека");
    return;
  }
  if (track.source === "spotify" && track.canDownload === false) {
    showToast("Треки Spotify воспроизводятся потоково и не сохраняются в MP3");
    return;
  }
  const fileName = `${track.artist} - ${track.title}.mp3`;
  showToast(`Скачиваем «${track.title}»...`, 0);

  if (window.__RUZTUNE_PLATFORM__?.mobile) {
    try {
      const res = await api.downloadMobile(track.url, fileName);
      if (!res.native) {
        // Fallback: save to local offline RuzTune folder if native bridge returned false
        const saved = await api.downloadSaveToDisk(track.url, fileName, true);
        if (saved.track) {
          state.localTracks.unshift(saved.track);
          renderApp(false);
        }
        showToast(`Сохранено в Папку RuzTune: ${saved.filename}`, 3800);
      }
      // Native Android/iOS dispatches 'ruztune-download-done' when download completes
    } catch (err) {
      showToast(`Ошибка скачивания: ${err.message}`);
    }
    return;
  }

  if (state.isDesktop) {
    try {
      const res = await api.downloadSaveToDisk(track.url, fileName, true);
      if (res.track) {
        state.localTracks.unshift(res.track);
        renderApp(false);
      }
      showToast(`Скачано в папку: ${res.filename}`, 4000);
    } catch (err) {
      showToast(`Ошибка скачивания: ${err.message}`);
    }
  } else {
    const a = document.createElement("a");
    a.href = `/api/download?url=${encodeURIComponent(track.url)}&name=${encodeURIComponent(fileName)}`;
    a.download = fileName;
    document.body.appendChild(a);
    a.click();
    a.remove();
    showToast(`Скачивание «${track.title}» начато`);
  }
}

// ===== Favorites (Deduplicated), Local Upload, Delete =====
async function toggleFavorite(track) {
  if (!track) return;
  const matchedIds = getLikedMatchIds(track);
  const nowLiked = matchedIds.length === 0;
  if (nowLiked) {
    state.likedIds.add(track.id);
    state.likedTracksCache[track.id] = track;
    _likedRevision++;
    if (state.filter === "liked") renderApp(false);
    else updatePlaybackUIOnly();
    try {
      await api.saveFavorite(track.id, true, track);
      showToast("Сохранено в Избранном", 2000);
      syncTrackLikeAcrossServices(track, true);
    } catch {
      showToast("Ошибка сохранения избранного");
    }
  } else {
    for (const id of matchedIds) {
      state.likedIds.delete(id);
      delete state.likedTracksCache[id];
    }
    _likedRevision++;
    if (state.filter === "liked") renderApp(false);
    else updatePlaybackUIOnly();
    try {
      await Promise.all(matchedIds.map((id) => api.saveFavorite(id, false, null)));
      showToast("Убрано из Избранного", 2000);
      syncTrackLikeAcrossServices(track, false);
    } catch {
      showToast("Ошибка сохранения избранного");
    }
  }
}

function probeAudioDuration(file) {
  return new Promise((resolve) => {
    const tmpUrl = URL.createObjectURL(file);
    const a = new Audio(tmpUrl);
    const done = (v) => { URL.revokeObjectURL(tmpUrl); resolve(v); };
    a.addEventListener("loadedmetadata", () => done(Math.round(a.duration || 0)));
    a.addEventListener("error", () => done(0));
    setTimeout(() => done(0), 2500);
  });
}

async function uploadAudioFilesToFolder(fileList) {
  const files = Array.from(fileList || []).filter(
    (f) => f.type.startsWith("audio/") || /\.(mp3|wav|flac|ogg|m4a|aac|opus|webm)$/i.test(f.name)
  );
  if (files.length === 0) {
    showToast("Выберите аудиофайлы (MP3, WAV, FLAC, OGG, M4A)");
    return;
  }
  showToast(`Сохраняем в папку RuzTune (0/${files.length})...`, 0);
  let ok = 0;
  let first = null;
  for (const file of files) {
    try {
      const dur = await probeAudioDuration(file);
      const track = await api.uploadLocalAudio(file, dur);
      state.localTracks.unshift(track);
      if (!first) first = track;
      ok++;
      showToast(`Сохраняем в папку RuzTune (${ok}/${files.length})...`, 0);
    } catch {}
  }
  if (ok > 0) {
    showToast(`Добавлено в папку RuzTune: ${ok} трек(ов)`);
    renderApp(false);
    if (!state.currentItem && first) playTrack(first, getDisplayedTracks());
  }
}

async function handleDeleteTrack(track) {
  if (!track) return;
  if (state.activePlaylistId) {
    const customPl = state.customPlaylists.find((p) => p.id === state.activePlaylistId);
    if (customPl) {
      if (customPl.source === "shared" && customPl.sharedId) {
        const key = track.sharedKey || (track.vkOwnerId && track.vkAudioId ? `vk_${track.vkOwnerId}_${track.vkAudioId}` : track.id);
        try {
          const res = await api.removeSharedFolderTrack(customPl.sharedId, key);
          state.sharedFolderTracks[customPl.id] = (state.sharedFolderTracks[customPl.id] || []).filter(
            (t) => t.id !== track.id && t.sharedKey !== key
          );
          if (res.folder) {
            customPl.trackCount = (res.folder.tracks || []).length;
            customPl.members = res.folder.members || customPl.members || [];
            await api.saveCustomPlaylists(state.customPlaylists).catch(() => {});
          }
          showToast(`Убрано из общей папки «${customPl.title}»`);
          renderApp(false);
        } catch (err) {
          showToast(`Ошибка удаления: ${err.message}`);
        }
        return;
      }
      customPl.trackIds = (customPl.trackIds || []).filter((id) => id !== track.id);
      await api.saveCustomPlaylists(state.customPlaylists).catch(() => {});
      showToast(`Убрано из плейлиста «${customPl.title}»`);
      renderApp(false);
      return;
    }
  }
  if (track.source === "local") {
    await api.deleteLocalTrack(track.id).catch(() => {});
    state.localTracks = state.localTracks.filter((t) => t.id !== track.id);
    state.likedIds.delete(track.id);
    delete state.likedTracksCache[track.id];
    _likedRevision++;
    for (const pl of state.customPlaylists) pl.trackIds = (pl.trackIds || []).filter((id) => id !== track.id);
    if (state.currentItem?.id === track.id) {
      stopAudioCompletely(); state.currentItem = null; state.isPlaying = false;
    }
    showToast(`Трек «${track.title}» удалён`);
    renderApp(false);
    return;
  }
  if (track.source === "vk" && state.vkToken && track.vkOwnerId && track.vkAudioId) {
    try {
      await api.deleteVkTrack(state.vkToken, track.vkOwnerId, track.vkAudioId);
      state.vkTracks = state.vkTracks.filter((t) => t.id !== track.id);
      state.vkTotalCount = Math.max(0, state.vkTotalCount - 1);
      showToast(`Трек «${track.title}» удалён из VK`);
      renderApp(false);
    } catch (err) {
      showToast(`VK: ${err.message}`);
    }
    return;
  }
  if ((track.source === "yandex" || track.source === "youtube" || track.source === "soundcloud" || track.source === "spotify") && canToggleTrackInProvider(track)) {
    await toggleTrackInProvider(track);
  }
}

// ===== VK Connect, Mixes, Search, Playlists =====
async function connectVkWithToken(token, silent = false) {
  const clean = (token || "").trim();
  if (!clean) {
    if (!silent) { state.vkError = "Сначала подтвердите вход в аккаунт ВКонтакте"; renderVkModal(); }
    return;
  }
  state.vkConnecting = true;
  state.vkError = "";
  state.vkStatusText = "Загружаем все треки, плейлисты и Микс дня из VK...";
  if (!silent) renderVkModal();

  try {
    const data = await api.connectVk(clean);
    stopVkQrPolling(false);
    state.vkToken = data.token || clean;
    state.vkUser = data.user;
    state.vkTracks = dedupeTracks(data.tracks || []);
    state.vkTotalCount = data.totalCount || state.vkTracks.length;
    state.vkPlaylists = data.playlists || [];
    state.vkPlaylistTracks = {};
    state.vkConnecting = false;
    state.vkModalOpen = false;
    renderVkModal();
    renderApp(false);

    // Refresh any open shared folder now that we have a fresh VK session
    const openShared = state.customPlaylists.find((p) => p.id === state.activePlaylistId && p.source === "shared");
    if (openShared) syncSharedFolder(openShared, true);

    // Build today's multi-source mixes right away on interactive connect (init() runs once after all providers settle)
    if (!silent) loadDailyMixes(false);
    pushNowPlayingToBackend(true);

    const welcomeName = getVkFirstName(state.vkUser);
    if (!silent) {
      showToast(
        `Добро пожаловать, ${welcomeName}! Аккаунт ВКонтакте подключён к RuzTune (${state.vkTracks.length} треков, ${state.vkPlaylists.length} плейлистов)`,
        5200
      );
    } else {
      showToast(`С возвращением, ${welcomeName}! Подключено к RuzTune (${state.vkTracks.length} треков)`, 3800);
    }
  } catch (err) {
    state.vkConnecting = false;
    if (!silent) { state.vkError = err.message || "Ошибка подключения к VK"; renderVkModal(); }
    else if (state.vkModalOpen) renderVkModal();
  }
}

async function disconnectVk(silent = false) {
  stopVkQrPolling(true);
  await api.disconnectVk().catch(() => {});
  state.vkUser = null;
  state.vkToken = "";
  state.vkTracks = [];
  state.vkTotalCount = 0;
  state.vkPlaylists = [];
  state.vkPlaylistTracks = {};
  state.vkSearchResults = [];
  state.mixes = null;
  state.activeMixView = null;
  if (state.activePlaylistId && state.activePlaylistId.startsWith("vkpl_")) {
    state.activePlaylistId = null;
  }
  if (state.currentItem?.source === "vk") {
    stopAudioCompletely(); state.currentItem = null; state.isPlaying = false;
  }
  state.vkModalOpen = false;
  renderVkModal();
  pushNowPlayingToBackend(true);
  if (!silent) {
    showToast("Вы вышли из аккаунта ВКонтакте");
    loadDailyMixes(false);
  }
  renderApp(false);
}

// ===== Yandex Music, SoundCloud & Spotify Auth / Library / Wave / Charts =====
let ymPollTimer = null;
let ymPollSeq = 0;
let spPollTimer = null;
let spPollSeq = 0;

function stopYandexPolling(cancelBackend = false) {
  ymPollSeq++;
  clearTimeout(ymPollTimer);
  ymPollTimer = null;
  state.ymAuth = { status: "idle", mode: "device", userCode: "", verificationUrl: "", error: "" };
  if (cancelBackend) api.yandexAuthCancel().catch(() => {});
}

async function startYandexDeviceAuth() {
  stopYandexPolling(false);
  const seq = ++ymPollSeq;
  state.ymAuth = { status: "loading", mode: "device", userCode: "", verificationUrl: "", error: "" };
  renderVkModal();
  try {
    const res = await api.yandexAuthStart();
    if (seq !== ymPollSeq || !state.vkModalOpen || state.ymUser) return;
    if (res.mode === "device" && res.userCode) {
      state.ymAuth = {
        status: "waiting",
        mode: "device",
        userCode: res.userCode,
        verificationUrl: res.verificationUrl || "https://ya.ru/device",
        error: "",
      };
      renderVkModal();
      ymPollTimer = setTimeout(() => pollYandexAuth(seq), Math.max(2000, (res.interval || 3) * 1000));
    } else {
      state.ymAuth = {
        status: "webview",
        mode: "webview",
        userCode: "",
        verificationUrl: res.oauthUrl || "",
        error: "",
      };
      renderVkModal();
    }
  } catch (err) {
    if (seq !== ymPollSeq) return;
    state.ymAuth = { status: "error", mode: "device", userCode: "", verificationUrl: "", error: err.message || "Ошибка Яндекс ID" };
    renderVkModal();
  }
}

async function pollYandexAuth(seq) {
  if (seq !== ymPollSeq || !state.vkModalOpen || state.ymUser) return;
  try {
    const res = await api.yandexAuthPoll();
    if (seq !== ymPollSeq || !state.vkModalOpen || state.ymUser) return;
    if (res.status === "authorized" && res.token) {
      stopYandexPolling(false);
      connectYandex(res.token, false);
      return;
    }
    if (res.status === "waiting") {
      ymPollTimer = setTimeout(() => pollYandexAuth(seq), 2800);
      return;
    }
    state.ymAuth = { ...state.ymAuth, status: res.status || "expired", error: res.message || "Код истёк" };
    renderVkModal();
  } catch {
    if (seq === ymPollSeq && state.vkModalOpen && !state.ymUser) {
      ymPollTimer = setTimeout(() => pollYandexAuth(seq), 3500);
    }
  }
}

async function openYandexWebLogin() {
  try {
    await api.yandexAuthOpen();
    showToast("Войдите в окне Яндекс ID — аккаунт подключится автоматически", 4200);
  } catch (err) {
    showToast(`Яндекс ID: ${err.message}`);
  }
}

async function connectYandex(token = "", silent = false) {
  state.ymConnecting = true;
  if (!silent) renderVkModal();
  try {
    const data = await api.yandexConnect(token);
    stopYandexPolling(false);
    state.ymUser = data.user || null;
    state.ymTracks = dedupeTracks(data.tracks || []);
    state.ymPlaylists = data.playlists || [];
    state.ymConnecting = false;
    state.activeAuthProvider = null;
    if (!silent) {
      state.vkModalOpen = false;
      renderVkModal();
      showToast(`Яндекс Музыка подключена (${state.ymTracks.length} треков, ${state.ymPlaylists.length} плейлистов)`, 4500);
    }
    renderApp(false);
    pushNowPlayingToBackend(true);
    loadYandexWave(false);
    if (!silent) loadDailyMixes(false);
  } catch (err) {
    state.ymConnecting = false;
    if (!silent) {
      state.ymAuth = { ...state.ymAuth, error: err.message || "Ошибка подключения к Яндекс Музыке" };
      renderVkModal();
      showToast(`Яндекс Музыка: ${err.message}`);
    }
  }
}

async function disconnectYandex(silent = false) {
  stopYandexPolling(true);
  await api.yandexDisconnect().catch(() => {});
  state.ymUser = null;
  state.ymTracks = [];
  state.ymPlaylists = [];
  state.ymWave = [];
  for (const k of Object.keys(state.providerPlaylistTracks)) {
    if (k.startsWith("ympl_")) delete state.providerPlaylistTracks[k];
  }
  if (state.activePlaylistId?.startsWith("ympl_")) state.activePlaylistId = null;
  if (state.filter === "yandex") state.filter = "all";
  if (state.currentItem?.source === "yandex") {
    stopAudioCompletely(); state.currentItem = null; state.isPlaying = false;
  }
  pushNowPlayingToBackend(true);
  renderVkModal();
  if (!silent) {
    showToast("Вы вышли из Яндекс Музыки");
    loadDailyMixes(false);
  }
  renderApp(false);
}

async function loadYandexWave(refresh = false) {
  if (!state.ymUser) return;
  state.ymWaveLoading = true;
  try {
    const res = await api.getYandexWave(refresh);
    state.ymWave = dedupeTracks(res.tracks || []);
    if (refresh && state.ymWave.length > 0) showToast("Моя волна (Яндекс) обновлена!");
  } catch {}
  finally {
    state.ymWaveLoading = false;
    if (state.tab === "collections") renderApp(false);
  }
}

async function startSoundcloudLogin() {
  state.scAuth = { status: "waiting", error: "" };
  renderVkModal();
  try {
    await api.soundcloudAuthLogin();
    showToast("Войдите в открывшемся окне SoundCloud — аккаунт подключится автоматически", 4600);
  } catch (err) {
    state.scAuth = { status: "error", error: err.message || "Не удалось открыть окно SoundCloud" };
    renderVkModal();
    showToast(`SoundCloud: ${err.message}`);
  }
}

async function connectSoundcloud(oauthToken = "", silent = false) {
  state.scConnecting = true;
  if (!silent) renderVkModal();
  try {
    const data = await api.soundcloudConnect(oauthToken);
    state.scUser = data.user || null;
    state.scTracks = dedupeTracks(data.tracks || []);
    state.scPlaylists = data.playlists || [];
    state.scConnecting = false;
    state.scAuth = { status: "idle", error: "" };
    state.activeAuthProvider = null;
    if (!silent) {
      state.vkModalOpen = false;
      renderVkModal();
      showToast(`SoundCloud подключён (${state.scTracks.length} треков, ${state.scPlaylists.length} плейлистов)`, 4500);
    }
    renderApp(false);
    pushNowPlayingToBackend(true);
    if (!silent) loadDailyMixes(false);
  } catch (err) {
    state.scConnecting = false;
    if (!silent) {
      const msg = err.message || "Ошибка подключения SoundCloud";
      state.scAuth = { status: "error", error: msg };
      state.vkError = msg;
      renderVkModal();
      showToast(`SoundCloud: ${msg}`);
    }
  }
}

async function disconnectSoundcloud(silent = false) {
  await api.soundcloudDisconnect().catch(() => {});
  state.scUser = null;
  state.scTracks = [];
  state.scPlaylists = [];
  state.scAuth = { status: "idle", error: "" };
  for (const k of Object.keys(state.providerPlaylistTracks)) {
    if (k.startsWith("scpl_")) delete state.providerPlaylistTracks[k];
  }
  if (state.activePlaylistId?.startsWith("scpl_")) state.activePlaylistId = null;
  if (state.filter === "soundcloud") state.filter = "all";
  if (state.currentItem?.source === "soundcloud") {
    stopAudioCompletely(); state.currentItem = null; state.isPlaying = false;
  }
  pushNowPlayingToBackend(true);
  renderVkModal();
  if (!silent) {
    showToast("Вы вышли из SoundCloud");
    loadDailyMixes(false);
  }
  renderApp(false);
}

// ===== YouTube Music Auth / Library / Disconnect =====
async function startYoutubeLogin() {
  state.ytAuth = { status: "waiting", error: "" };
  renderVkModal();
  try {
    await api.youtubeAuthLogin();
    showToast("Войдите в открывшемся окне YouTube Music — аккаунт подключится автоматически", 4600);
  } catch (err) {
    state.ytAuth = { status: "error", error: err.message || "Не удалось открыть окно YouTube Music" };
    renderVkModal();
    showToast(`YouTube Music: ${err.message}`);
  }
}

async function connectYoutube(cookie = "", sapisid = "", silent = false) {
  state.ytConnecting = true;
  if (!silent) renderVkModal();
  try {
    const data = await api.youtubeConnect(cookie, sapisid);
    state.ytUser = data.user || null;
    state.ytTracks = dedupeTracks(data.tracks || []);
    state.ytPlaylists = data.playlists || [];
    state.ytConnecting = false;
    state.ytAuth = { status: "idle", error: "" };
    state.activeAuthProvider = null;
    if (!silent) {
      state.vkModalOpen = false;
      renderVkModal();
      showToast(`YouTube Music подключён (${state.ytTracks.length} треков, ${state.ytPlaylists.length} плейлистов)`, 4600);
    }
    renderApp(false);
    pushNowPlayingToBackend(true);
    if (!silent) loadDailyMixes(false);
  } catch (err) {
    state.ytConnecting = false;
    if (!silent) {
      const msg = err.message || "Ошибка подключения YouTube Music";
      state.ytAuth = { status: "error", error: msg };
      state.vkError = msg;
      renderVkModal();
      showToast(`YouTube Music: ${msg}`);
    }
  }
}

async function disconnectYoutube(silent = false) {
  await api.youtubeDisconnect().catch(() => {});
  state.ytUser = null;
  state.ytTracks = [];
  state.ytPlaylists = [];
  state.ytAuth = { status: "idle", error: "" };
  for (const k of Object.keys(state.providerPlaylistTracks)) {
    if (k.startsWith("ytpl_")) delete state.providerPlaylistTracks[k];
  }
  if (state.activePlaylistId?.startsWith("ytpl_")) state.activePlaylistId = null;
  if (state.filter === "youtube") state.filter = "all";
  if (state.currentItem?.source === "youtube") {
    stopAudioCompletely(); state.currentItem = null; state.isPlaying = false;
  }
  pushNowPlayingToBackend(true);
  renderVkModal();
  if (!silent) {
    showToast("Вы вышли из YouTube Music");
    loadDailyMixes(false);
  }
  renderApp(false);
}

async function loadSoundcloudCharts() {
  state.scChartsLoading = true;
  try {
    const res = await api.getSoundcloudCharts();
    state.scCharts = dedupeTracks(res.tracks || []);
  } catch {}
  finally {
    state.scChartsLoading = false;
    if (state.tab === "collections") renderApp(false);
  }
}

function stopSpotifyPolling(cancelBackend = false) {
  spPollSeq++;
  clearTimeout(spPollTimer);
  spPollTimer = null;
  state.spAuth = { status: "idle", authUrl: "", error: "" };
  if (cancelBackend) api.spotifyAuthCancel().catch(() => {});
}

async function startSpotifyAuth(mode = "window") {
  stopSpotifyPolling(false);
  const seq = ++spPollSeq;
  state.spAuth = { status: "loading", authUrl: "", error: "" };
  renderVkModal();
  try {
    const res = await api.spotifyAuthStart(mode);
    if (seq !== spPollSeq || !state.vkModalOpen || state.spUser) return;
    state.spAuth = { status: "waiting", authUrl: res.authUrl || "", error: "" };
    renderVkModal();
    spPollTimer = setTimeout(() => pollSpotifyAuth(seq), 1200);
  } catch (err) {
    if (seq !== spPollSeq) return;
    state.spAuth = { status: "error", authUrl: "", error: sanitizeSpotifyError(err.message) };
    renderVkModal();
  }
}

async function pollSpotifyAuth(seq) {
  if (seq !== spPollSeq || !state.vkModalOpen || state.spUser) return;
  try {
    const res = await api.spotifyAuthPoll();
    if (seq !== spPollSeq || !state.vkModalOpen || state.spUser) return;
    if (res.status === "authorized") {
      stopSpotifyPolling(false);
      connectSpotify(false);
      return;
    }
    if (res.status === "waiting") {
      spPollTimer = setTimeout(() => pollSpotifyAuth(seq), 1400);
      return;
    }
    state.spAuth = { ...state.spAuth, status: res.status || "error", error: sanitizeSpotifyError(res.message || "Вход в Spotify не завершён") };
    renderVkModal();
  } catch {
    if (seq === spPollSeq && state.vkModalOpen && !state.spUser) {
      spPollTimer = setTimeout(() => pollSpotifyAuth(seq), 2200);
    }
  }
}

function sanitizeSpotifyError(msg) {
  const raw = String(msg || "").trim();
  if (!raw) return "Ошибка подключения Spotify";
  if (/rate\s*limit|\bapi\b/i.test(raw)) {
    return "Spotify временно ограничил число запросов — попробуйте чуть позже";
  }
  return raw;
}

async function connectSpotify(silent = false) {
  state.spConnecting = true;
  if (!silent) renderVkModal();
  try {
    const data = await api.spotifyConnect();
    stopSpotifyPolling(false);
    state.spUser = data.user || null;
    state.spTracks = dedupeTracks(data.tracks || []);
    state.spPlaylists = data.playlists || [];
    state.spConnecting = false;
    state.activeAuthProvider = null;
    if (!silent) {
      state.vkModalOpen = false;
      renderVkModal();
      showToast(`Spotify подключён (${state.spTracks.length} треков)`, 4200);
    } else if (state.vkModalOpen) {
      renderVkModal();
    }
    renderApp(false);
    pushNowPlayingToBackend(true);
    if (!silent) loadDailyMixes(false);
  } catch (err) {
    state.spConnecting = false;
    if (!silent) {
      const cleanErr = sanitizeSpotifyError(err.message);
      state.spAuth = { ...state.spAuth, error: cleanErr };
      renderVkModal();
      showToast(`Spotify: ${cleanErr}`);
    } else if (state.vkModalOpen) {
      renderVkModal();
    }
  }
}

async function disconnectSpotify(silent = false) {
  stopSpotifyPolling(true);
  await api.spotifyDisconnect().catch(() => {});
  state.spUser = null;
  state.spTracks = [];
  state.spPlaylists = [];
  for (const k of Object.keys(state.providerPlaylistTracks)) {
    if (k.startsWith("sppl_")) delete state.providerPlaylistTracks[k];
  }
  if (state.activePlaylistId?.startsWith("sppl_")) state.activePlaylistId = null;
  if (state.filter === "spotify") state.filter = "all";
  if (state.currentItem?.source === "spotify") {
    stopAudioCompletely(); state.currentItem = null; state.isPlaying = false;
  }
  pushNowPlayingToBackend(true);
  renderVkModal();
  if (!silent) {
    showToast("Вы вышли из Spotify");
    loadDailyMixes(false);
  }
  renderApp(false);
}

let searchReqSeq = 0;
let radioReqSeq = 0;

function hasCustomMixPrefs(p = state.settings.mixPrefs) {
  return Boolean(p && (p.mood || p.familiarity || p.language));
}

async function loadDailyMixes(forceRefresh = false) {
  state.mixesLoading = true;
  if (state.tab === "collections") {
    for (const id of ["refreshMixBtn", "refreshMixSmallBtn"]) {
      document.getElementById(id)?.classList.add("is-spinning");
    }
  }
  try {
    const prefs = state.settings.mixPrefs || DEFAULT_SETTINGS.mixPrefs;
    const res = await api.getDailyMixes(state.vkToken, forceRefresh, prefs);
    state.mixes = res.mixes;
    purgeDislikedFromMemory();
    if (forceRefresh) showToast("Подборки и Волна дня обновлены!");
  } catch {}
  finally {
    state.mixesLoading = false;
    if (state.tab === "collections") renderApp(false);
  }
}

async function openDiscoverSection(kind, card) {
  if (!card) return;
  state.discoverLoadingId = card.id;
  showToast(`Собираем «${card.title}»...`, 2200);
  try {
    const res = await api.discoverVkSection(state.vkToken, {
      kind,
      id: card.id,
      title: card.title,
      genreId: card.genreId ?? null,
      query: card.query || card.title,
    });
    const sec = res.section;
    if (sec && sec.tracks?.length > 0) {
      state.activeMixView = sec;
      state.activePlaylistId = null;
      state.tab = "library";
      state.renderedTrackLimit = 100;
      renderApp(true);
      playTrack(sec.tracks[0], sec.tracks, true);
    } else {
      showToast(`Пока не удалось найти треки для «${card.title}»`);
    }
  } catch (err) {
    showToast(`Ошибка подборки: ${err.message}`);
  } finally {
    state.discoverLoadingId = null;
  }
}

function getPartitionedSearchTracks() {
  const q = state.searchQuery.trim().toLowerCase();
  if (!q) return { owned: [], fresh: [], combined: [] };

  const activeSources = new Set(state.searchSources);
  const ownedPrimary = [];
  const ownedOther = [];
  const ownedIds = new Set();
  const ownedKeys = new Set();
  const normKey = (t) => `${(t.artist || "").trim().toLowerCase()}|${(t.title || "").trim().toLowerCase()}`;

  // 1. First: user's already added tracks across the entire library (prioritizing selected sources + local)
  for (const t of getAllLibraryTracks()) {
    const src = t.source || "local";
    if (
      (t.title || "").toLowerCase().includes(q) ||
      (t.artist || "").toLowerCase().includes(q) ||
      (t.album || "").toLowerCase().includes(q)
    ) {
      if (!ownedIds.has(t.id)) {
        ownedIds.add(t.id);
        const k = normKey(t);
        if (k && k !== "|") ownedKeys.add(k);
        if (src === "local" || activeSources.size === 0 || activeSources.has(src)) {
          ownedPrimary.push(t);
        } else {
          ownedOther.push(t);
        }
      }
    }
  }
  const owned = [...ownedPrimary, ...ownedOther];

  // 2. Second: unified global search results strictly from selected platform(s)
  const fresh = [];
  const freshIds = new Set();
  for (const t of state.vkSearchResults) {
    if (activeSources.size > 0 && t.source && !activeSources.has(t.source)) continue;
    const k = normKey(t);
    const inMine = ownedIds.has(t.id) || (k && k !== "|" && ownedKeys.has(k)) || Boolean(findInProviderLibrary(t));
    if (inMine) {
      if (!ownedIds.has(t.id) && !(k && k !== "|" && ownedKeys.has(k))) {
        ownedIds.add(t.id);
        if (k && k !== "|") ownedKeys.add(k);
        owned.push(t);
      }
    } else if (!freshIds.has(t.id)) {
      freshIds.add(t.id);
      fresh.push(t);
    }
  }

  return { owned, fresh, combined: [...owned, ...fresh] };
}

function getCombinedSearchTracks() {
  return getPartitionedSearchTracks().combined;
}

function getSearchTargetLabel() {
  const active = state.searchSources || [];
  if (active.length === 1) {
    const id = active[0];
    if (id === "vk") return "Найдено в VK Музыке";
    if (id === "yandex") return "Найдено в Яндекс Музыке";
    if (id === "youtube") return "Найдено в YouTube Music";
    if (id === "soundcloud") return "Найдено в SoundCloud";
    if (id === "spotify") return "Найдено в Spotify";
  }
  return "Найдено на площадках";
}

function renderSearchDiagnosticsHtml() {
  const errs = state.searchErrors || {};
  const active = state.searchSources && state.searchSources.length > 0 ? state.searchSources : ["vk", "yandex", "youtube", "soundcloud", "spotify"];
  const items = [];
  if (errs._global) {
    items.push({ id: "_global", label: "Поиск", msg: errs._global, needsAuth: false });
  }
  for (const id of active) {
    if (errs[id]) {
      const msg = String(errs[id]);
      items.push({
        id,
        label: getSourceLabel(id),
        msg,
        needsAuth: /не вошли|сессия|войдите/i.test(msg),
      });
    }
  }
  if (items.length === 0) return "";
  const anyAuth = items.some((x) => x.needsAuth);
  return `
    <div class="search-diag-box">
      <div class="search-diag-hdr">
        <span>Причины отсутствия результатов по сервисам</span>
        ${anyAuth ? `<button class="btn-glass" id="searchVkBtn" type="button" style="padding:5px 12px;font-size:11.5px;min-height:28px">${SVG.link}<span>Подключить сервисы</span></button>` : ""}
      </div>
      <div class="search-diag-list">
        ${items
          .map(
            (it) => `
              <div class="search-diag-item">
                ${it.id !== "_global" ? renderProviderLogo(it.id, 16) : `<span style="color:var(--accent)">!</span>`}
                <span><strong>${escapeHtml(it.label)}:</strong> ${escapeHtml(it.msg)}</span>
              </div>
            `
          )
          .join("")}
      </div>
    </div>
  `;
}

function renderSearchResultsHtml() {
  const q = state.searchQuery.trim();
  const { owned, fresh, combined } = getPartitionedSearchTracks();
  const connected = new Set(getConnectedSources());
  const diagHtml = !state.vkSearching ? renderSearchDiagnosticsHtml() : "";
  if (!q) {
    return `
      <div class="empty-state">
        <div class="empty-icon-wrap">${SVG.search}</div>
        <div class="empty-title">Единый поиск по всем сервисам</div>
        <p class="empty-desc">
          ${
            connected.size > 0
              ? "Сначала показываются треки из вашей медиатеки, а ниже — результаты поиска на выбранных площадках."
              : "Поиск по SoundCloud работает сразу без входа. Подключите VK, Яндекс Музыку, YouTube Music или Spotify для поиска по всем сервисам."
          }
        </p>
        ${connected.size === 0 ? `<button class="btn-lime" id="searchVkBtn">${SVG.link}<span>Подключить сервисы</span></button>` : ""}
      </div>
    `;
  }
  if (combined.length === 0) {
    return `
      <div class="empty-state">
        <div class="empty-title">${state.vkSearching ? "Ищем на выбранных площадках..." : "Ничего не найдено"}</div>
        <p class="empty-desc">${
          state.vkSearching
            ? "Загружаем результаты с выбранных музыкальных сервисов..."
            : diagHtml
            ? "На выбранных площадках выполнить поиск не удалось — подробности ниже."
            : "Попробуйте другой запрос или выберите дополнительные площадки выше."
        }</p>
      </div>
      ${diagHtml}
    `;
  }
  let html = "";
  if (owned.length > 0) {
    html += `
      <div class="search-group-hdr">
        <span class="search-group-title">В вашей медиатеке</span>
        <span class="search-group-pill owned">Уже добавлено · ${owned.length}</span>
      </div>
      ${renderTrackRowsHtml(owned, { allowDelete: false, ownedBadge: true })}
    `;
  }
  if (fresh.length > 0) {
    html += `
      <div class="search-group-hdr" style="${owned.length > 0 ? "margin-top:14px" : ""}">
        <span class="search-group-title">${escapeHtml(getSearchTargetLabel())}</span>
        <span class="search-group-pill">На площадках · ${fresh.length}</span>
      </div>
      ${renderTrackRowsHtml(fresh, { allowDelete: false })}
    `;
  } else if (state.vkSearching) {
    html += `
      <div class="search-group-hdr" style="margin-top:12px">
        <span class="search-group-title" style="color:var(--text-secondary)">Ищем треки на выбранных площадках...</span>
        ${renderEqWaves(true)}
      </div>
    `;
  }
  html += diagHtml;
  return html;
}

function bindTrackRowHandlers(rootEl, listProvider) {
  if (!rootEl) return;
  rootEl.querySelectorAll("[data-open-artist]").forEach((el) => {
    el.addEventListener("click", (e) => {
      e.stopPropagation();
      const artistStr = el.getAttribute("data-open-artist") || "";
      const src = el.getAttribute("data-artist-src") || "";
      if (artistStr) handleArtistClick(artistStr, src);
    });
  });
  rootEl.querySelectorAll("[data-play-track]").forEach((el) => {
    el.addEventListener("click", (e) => {
      if (e.target.closest("button, [data-open-artist]")) return;
      const id = el.getAttribute("data-play-track");
      const fromMix = el.getAttribute("data-from-mix") === "1";
      const list = listProvider();
      const tr = list.find((t) => t.id === id) || getAllTracksMap().get(id);
      if (tr) playTrack(tr, list, fromMix);
    });
  });
  rootEl.querySelectorAll("[data-like-track]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const tr = getAllTracksMap().get(btn.getAttribute("data-like-track"));
      if (tr) toggleFavorite(tr);
    });
  });
  rootEl.querySelectorAll("[data-dl-track]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const tr = getAllTracksMap().get(btn.getAttribute("data-dl-track"));
      if (tr) downloadTrackToPC(tr);
    });
  });
  rootEl.querySelectorAll("[data-add-pl-track]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      state.addToPlTrackId = btn.getAttribute("data-add-pl-track");
      renderAddToPlaylistModal();
    });
  });
  rootEl.querySelectorAll("[data-del-track]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const tr = getAllTracksMap().get(btn.getAttribute("data-del-track"));
      if (tr) handleDeleteTrack(tr);
    });
  });
}

function updateSearchResultsInPlace() {
  const container = document.getElementById("searchResultsContainer");
  const spinner = document.getElementById("searchLoadingIndicator");
  const clearBtn = document.getElementById("clearMusicSearchBtn");
  const topClear = document.getElementById("clearGlobalSearchBtn");
  const hasQ = Boolean(state.searchQuery.length > 0);
  if (clearBtn) clearBtn.classList.toggle("hidden", !hasQ);
  if (topClear) topClear.classList.toggle("hidden", !hasQ);
  if (spinner) spinner.innerHTML = state.vkSearching ? renderEqWaves(true) : "";
  if (container) {
    container.innerHTML = renderSearchResultsHtml();
    bindTrackRowHandlers(container, getCombinedSearchTracks);
    container.querySelector("#searchVkBtn")?.addEventListener("click", () => {
      state.vkModalOpen = true;
      state.vkError = "";
      renderVkModal();
    });
  }
}

async function performMusicSearch(q) {
  state.searchQuery = q;
  const reqId = ++searchReqSeq;
  if (!q.trim()) {
    state.vkSearchResults = [];
    state.searchErrors = {};
    state.vkSearching = false;
    updateSearchResultsInPlace();
    return;
  }
  const activeSources = state.searchSources.length > 0 ? state.searchSources : ["vk", "yandex", "youtube", "soundcloud", "spotify"];
  state.vkSearching = true;
  state.searchErrors = {};
  updateSearchResultsInPlace();
  try {
    const res = await api.unifiedSearch(q, activeSources, state.vkToken || "");
    if (reqId !== searchReqSeq) return;
    state.vkSearchResults = res.tracks || [];
    state.searchErrors = res.errors || {};
  } catch (err) {
    if (reqId === searchReqSeq) {
      state.searchErrors = { _global: err.message || "Не удалось выполнить поиск" };
      showToast(`Поиск: ${err.message}`);
    }
  } finally {
    if (reqId === searchReqSeq) {
      state.vkSearching = false;
      updateSearchResultsInPlace();
    }
  }
}

function renderRadioGridHtml() {
  return state.radioStations
    .map((st) => {
      const isCur = state.currentItem?.isRadio && state.currentItem?.id === st.id;
      const initials = st.name.slice(0, 2).toUpperCase();
      return `
        <div class="radio-card ${isCur ? "is-playing" : ""}" data-play-radio="${st.id}">
          <div class="radio-icon" style="background:${st.accent || "linear-gradient(135deg,#2563eb,#0f172a)"}">
            ${st.favicon ? `<img src="${escapeHtml(st.favicon)}" alt="${escapeHtml(initials)}" onerror="this.replaceWith(document.createTextNode(this.alt))" />` : escapeHtml(initials)}
          </div>
          <div class="tr-meta" style="flex:1">
            <div class="radio-badge">${isCur ? `<span class="live-dot"></span><span>В ЭФИРЕ</span>` : `<span>LIVE${st.bitrate ? ` • ${st.bitrate}k` : ""}</span>`}</div>
            <span class="tr-title">${escapeHtml(st.name)}</span>
            <span class="tr-artist">${escapeHtml(st.tags)}</span>
          </div>
          <div>${isCur ? renderEqWaves(state.isPlaying) : `<span style="color:var(--accent)">${SVG.play}</span>`}</div>
        </div>
      `;
    })
    .join("");
}

function updateRadioResultsInPlace() {
  const grid = document.getElementById("radioResultsContainer");
  const spinner = document.getElementById("radioLoadingIndicator");
  const clearBtn = document.getElementById("clearRadioSearchBtn");
  if (clearBtn) clearBtn.classList.toggle("hidden", !state.radioQuery.length);
  if (spinner) spinner.innerHTML = state.radioLoading ? renderEqWaves(true) : "";
  if (grid) {
    grid.innerHTML = renderRadioGridHtml();
    grid.querySelectorAll("[data-play-radio]").forEach((el) => {
      el.addEventListener("click", () => {
        const st = state.radioStations.find((s) => s.id === el.getAttribute("data-play-radio"));
        if (st) playRadioStation(st);
      });
    });
  }
}

async function syncSharedFolder(pl, silent = false) {
  if (!pl || !pl.sharedId) return;
  state.sharedFolderLoading = pl.id;
  if (!silent && state.tab === "library" && state.activePlaylistId === pl.id) {
    renderApp(false);
  }
  try {
    const res = await api.fetchSharedFolder(pl.sharedId, state.vkToken || "");
    const folder = res.folder;
    const resolved = dedupeTracks(res.tracks || []);
    state.sharedFolderTracks[pl.id] = resolved;
    if (folder) {
      pl.title = folder.title || pl.title;
      pl.members = folder.members || pl.members || [];
      pl.trackCount = resolved.length;
      pl.shareUrl = res.shareUrl || pl.shareUrl || `https://ruzzik-off.github.io/ruztune/?folder=${pl.sharedId}`;
      await api.saveCustomPlaylists(state.customPlaylists).catch(() => {});
    }
    if (!silent) showToast(`Общая папка «${pl.title}» обновлена (${resolved.length} трек.)`, 2400);
  } catch (err) {
    if (!silent) showToast(`Не удалось загрузить общую папку: ${err.message}`);
  } finally {
    state.sharedFolderLoading = null;
    if (state.tab === "library" && state.activePlaylistId === pl.id) renderApp(false);
  }
}

async function convertPlaylistToShared(pl) {
  if (!pl || pl.source === "shared") return;
  const map = getAllTracksMap();
  const vkTracks = (pl.trackIds || [])
    .map((id) => map.get(id))
    .filter((t) => t && (t.vkOwnerId && t.vkAudioId || t.artist && t.title))
    .map(toSharedTrackMeta);
  showToast("Создаём общую папку в облаке...", 0);
  try {
    const res = await api.createSharedFolder(pl.title, getCurrentUserLabel(), vkTracks);
    const folder = res.folder;
    pl.source = "shared";
    pl.sharedId = folder.id;
    pl.shareUrl = res.shareUrl || `https://ruzzik-off.github.io/ruztune/?folder=${folder.id}`;
    pl.members = folder.members || [getCurrentUserLabel()];
    pl.trackCount = (folder.tracks || []).length;
    await api.saveCustomPlaylists(state.customPlaylists).catch(() => {});
    await syncSharedFolder(pl, true);
    state.shareFolderModalPlId = pl.id;
    renderShareFolderModal();
    renderApp(false);
    showToast(`Папка «${pl.title}» теперь общая! Скопируйте ссылку для друзей`, 3600);
  } catch (err) {
    showToast(`Ошибка публикации папки: ${err.message}`);
  }
}

async function openPlaylist(playlistId) {
  state.activeMixView = null;
  state.activePlaylistId = playlistId;
  state.tab = "library";
  state.filter = "all";
  state.renderedTrackLimit = 90;

  const customPl = state.customPlaylists.find((p) => p.id === playlistId);
  if (customPl && customPl.source === "shared" && customPl.sharedId) {
    renderApp(true);
    await syncSharedFolder(customPl, true);
    return;
  }

  const vkPl = state.vkPlaylists.find((p) => p.id === playlistId);
  if (vkPl && !state.vkPlaylistTracks[playlistId] && state.vkToken) {
    state.vkPlaylistLoading = playlistId;
    renderApp(true);
    try {
      const data = await api.getVkPlaylistTracks(state.vkToken, vkPl.vkOwnerId, vkPl.vkPlaylistId, vkPl.accessKey || "");
      state.vkPlaylistTracks[playlistId] = dedupeTracks(data.tracks || []);
      vkPl.count = data.totalCount || state.vkPlaylistTracks[playlistId].length;
    } catch (err) {
      showToast(`Ошибка загрузки плейлиста: ${err.message}`);
      state.vkPlaylistTracks[playlistId] = [];
    } finally {
      state.vkPlaylistLoading = null;
      renderApp(false);
    }
    return;
  }

  const ymPl = state.ymPlaylists.find((p) => p.id === playlistId);
  const ytPl = state.ytPlaylists.find((p) => p.id === playlistId);
  const scPl = state.scPlaylists.find((p) => p.id === playlistId);
  const spPl = state.spPlaylists.find((p) => p.id === playlistId);
  const provPl = ymPl || ytPl || scPl || spPl;
  if (provPl && !state.providerPlaylistTracks[playlistId]) {
    state.providerPlaylistLoading = playlistId;
    renderApp(true);
    try {
      let data;
      if (ymPl) data = await api.getYandexPlaylistTracks(ymPl.ownerUid ?? ymPl.ymOwnerUid ?? 0, ymPl.kind ?? ymPl.ymKind ?? 0);
      else if (ytPl) data = await api.getYoutubePlaylistTracks(ytPl.nativeId ?? ytPl.ytPlaylistId ?? "");
      else if (scPl) data = await api.getSoundcloudPlaylistTracks(scPl.nativeId ?? scPl.scPlaylistId ?? "");
      else data = await api.getSpotifyPlaylistTracks(spPl.nativeId ?? spPl.spPlaylistId ?? "");
      state.providerPlaylistTracks[playlistId] = dedupeTracks(data.tracks || []);
      provPl.count = data.totalCount || state.providerPlaylistTracks[playlistId].length;
    } catch (err) {
      showToast(`Ошибка загрузки плейлиста: ${err.message}`);
      state.providerPlaylistTracks[playlistId] = [];
    } finally {
      state.providerPlaylistLoading = null;
      renderApp(false);
    }
  } else {
    renderApp(true);
  }
}

async function loadRadioStations(q = state.radioQuery, tag = state.radioTag) {
  const reqId = ++radioReqSeq;
  state.radioLoading = true;
  if (state.tab === "collections") updateRadioResultsInPlace();
  try {
    const data = await api.getRadioStations(q, tag === "all" ? "" : tag);
    if (reqId !== radioReqSeq) return;
    state.radioStations = data.stations || [];
  } catch {}
  finally {
    if (reqId === radioReqSeq) {
      state.radioLoading = false;
      if (state.tab === "collections") updateRadioResultsInPlace();
    }
  }
}

// ===== Toggle HUD (Point 5: H + J always-on-top, closes ONLY on X or H + J) =====
function toggleHudOverlay() {
  if (mobileLayout()) return;
  if (state.isDesktop) {
    api.toggleNativeHud().catch(() => {});
  } else {
    state.settings.overlayEnabled = !state.settings.overlayEnabled;
    persistSettings(true);
    renderApp(false);
  }
}

// ===== Views Rendering =====
function renderTopBar() {
  const tabIcons = { library: SVG.music, collections: SVG.sparkles, search: SVG.search, playlists: SVG.folder, settings: SVG.settings };
  const navTabs = [
    { id: "library", label: "Моя музыка" },
    { id: "collections", label: "Подборки" },
    { id: "search", label: "Поиск" },
    { id: "playlists", label: "Плейлисты" },
    { id: "settings", label: "Настройки" },
  ];

  const connected = getConnectedSources();
  const primaryPhoto = state.vkUser?.photo || state.ymUser?.avatar || state.ytUser?.avatar || state.spUser?.avatar || state.scUser?.avatar || "";
  const primaryName = state.vkUser
    ? getVkFirstName(state.vkUser)
    : state.ymUser?.name || state.ytUser?.name || state.spUser?.name || state.scUser?.name || "";
  const extraCount = Math.max(0, connected.length - 1);
  const userBtn = connected.length > 0
    ? `<button class="avatar-pill connected" id="topUserBtn" title="Подключённые музыкальные сервисы">
         ${primaryPhoto ? `<img class="avatar-img" src="${escapeHtml(primaryPhoto)}" alt="" />` : SVG.user}
         <span>${escapeHtml(primaryName)}${extraCount > 0 ? ` · +${extraCount}` : ""}</span>
       </button>`
    : `<button class="avatar-pill" id="topUserBtn" title="Подключить музыкальные сервисы">
         ${SVG.link}
         <span>Источники</span>
       </button>`;

  return `
    <header class="ios-topbar">
      <div class="topbar-left">
        <button class="icon-glass-btn" id="toggleSidebarBtn" title="Свернуть боковую панель">${SVG.panel}</button>
        <div class="brand-chip" data-tab="library">
          <img class="brand-logo-img" src="/assets/logo.png" alt="RuzTune" />
          <span class="brand-name">RuzTune</span>
        </div>
      </div>

      <nav class="floating-tab-bar">
        ${navTabs.map((t) => `<button class="ftab ${state.tab === t.id ? "active" : ""}" data-tab="${t.id}" aria-label="${t.label}">${tabIcons[t.id]}<span>${t.label}</span></button>`).join("")}
      </nav>

      <div class="topbar-right">
        <div class="ios-search-box">
          ${SVG.search}
          <input class="ios-search-input" id="globalSearchInput" type="search" placeholder="Найти трек или артиста..." value="${escapeHtml(state.searchQuery)}" />
          <button class="search-clear-btn ${state.searchQuery ? "" : "hidden"}" id="clearGlobalSearchBtn" type="button" aria-label="Очистить поиск">${SVG.close}</button>
        </div>
        <button class="icon-glass-btn ${state.tab === "settings" ? "active" : ""}" data-tab="settings" title="Настройки">${SVG.settings}</button>
        ${userBtn}
      </div>
    </header>
  `;
}

function renderSidebar() {
  const totalCount = getAllLibraryTracks().length;
  const likedCount = getDeduplicatedLikedCount();
  const allPlaylists = getAllPlaylists();
  const plCollapsed = Boolean(state.settings.playlistsCollapsed);
  const connected = getConnectedSources();
  const primaryPhoto = state.vkUser?.photo || state.ymUser?.avatar || state.ytUser?.avatar || state.spUser?.avatar || state.scUser?.avatar || "";
  const primaryName = state.vkUser
    ? getVkFirstName(state.vkUser)
    : state.ymUser?.name || state.ytUser?.name || state.spUser?.name || state.scUser?.name || "";

  return `
    <aside class="ios-sidebar ${state.sidebarCollapsed ? "collapsed" : ""}">
      <div class="sb-brand-row">
        <div class="sb-brand-left" data-tab="collections" title="RuzTune — Главная">
          <img class="sb-brand-logo" src="/assets/logo.png" alt="RuzTune" />
          <span class="sb-brand-name sb-hide-collapsed">RuzTune</span>
        </div>
        <button class="sb-collapse-icon-btn" id="sbToggleCollapseBtn" type="button" title="${state.sidebarCollapsed ? "Развернуть панель" : "Свернуть панель"}">${SVG.panel}</button>
      </div>

      <nav class="sb-primary-nav" aria-label="Навигация">
        <div class="sb-nav-item ${state.tab === "search" ? "active" : ""}" data-tab="search" title="Поиск">
          <span class="sb-nav-icon">${SVG.search}</span>
          <span class="sb-hide-collapsed">Поиск</span>
        </div>
        <div class="sb-nav-item ${state.tab === "collections" ? "active" : ""}" data-tab="collections" title="Главная">
          <span class="sb-nav-icon">${SVG.home}</span>
          <span class="sb-hide-collapsed">Главная</span>
        </div>
        <div class="sb-nav-item ${state.tab === "library" && !state.activePlaylistId && !state.activeMixView && state.filter !== "liked" && state.filter !== "local" ? "active" : ""}" data-sb-filter="all" title="Коллекция">
          <span class="sb-nav-icon">${SVG.music}</span>
          <span class="sb-hide-collapsed" style="flex:1">Коллекция</span>
          <span class="sb-count sb-hide-collapsed">${totalCount}</span>
        </div>
        <div class="sb-nav-item ${state.tab === "playlists" ? "active" : ""}" data-tab="playlists" title="Плейлисты">
          <span class="sb-nav-icon">${SVG.folder}</span>
          <span class="sb-hide-collapsed" style="flex:1">Плейлисты</span>
          ${allPlaylists.length > 0 ? `<span class="sb-count sb-hide-collapsed">${allPlaylists.length}</span>` : ""}
        </div>
        <div class="sb-nav-item ${state.tab === "settings" ? "active" : ""}" data-tab="settings" title="Настройки">
          <span class="sb-nav-icon">${SVG.settings}</span>
          <span class="sb-hide-collapsed">Настройки</span>
        </div>
      </nav>

      <div class="sb-divider"></div>

      <div class="sb-quick-list">
        <div class="sb-item ${state.tab === "library" && !state.activePlaylistId && state.filter === "liked" ? "active" : ""}" data-sb-filter="liked" title="Мне нравится">
          <span class="sb-item-left">${SVG.heart}<span class="sb-hide-collapsed">Мне нравится</span></span>
          <span class="sb-count sb-hide-collapsed">${likedCount}</span>
        </div>
        <div class="sb-item ${state.tab === "library" && !state.activePlaylistId && state.filter === "local" ? "active" : ""}" data-sb-filter="local" title="Папка RuzTune">
          <span class="sb-item-left">${SVG.disc}<span class="sb-hide-collapsed">Папка RuzTune</span></span>
          <span class="sb-count sb-hide-collapsed">${state.localTracks.length}</span>
        </div>
      </div>

      <!-- Collapsible Playlists Section (wheel-scrollable) -->
      <div class="sb-pl-section ${plCollapsed ? "collapsed" : ""}">
        <div class="sb-collapse-hdr sb-hide-collapsed" id="togglePlaylistsCollapseBtn" title="${plCollapsed ? "Развернуть плейлисты" : "Свернуть плейлисты"}">
          <span style="display:inline-flex;align-items:center;gap:6px;font-size:11px;font-weight:700;letter-spacing:0.05em;color:var(--text-muted)">
            <span class="sb-chevron ${plCollapsed ? "collapsed" : ""}">${SVG.chevron}</span>
            <span>Плейлисты</span>
          </span>
          <button id="sbCreatePlBtn" title="Создать плейлист или общую папку" style="background:none;border:none;color:var(--text-secondary);cursor:pointer;display:inline-flex;padding:2px">${SVG.plus}</button>
        </div>

        <div class="sb-pl-collapsible ${plCollapsed ? "collapsed" : ""}">
          <div class="sb-list">
            ${
              allPlaylists.length === 0
                ? `<div class="sb-hide-collapsed" style="padding:8px 10px;font-size:12px;color:var(--text-muted)">Пока нет плейлистов</div>`
                : allPlaylists
                    .map((pl) => {
                      const isShared = pl.source === "shared";
                      const isRemote = pl.source === "vk" || pl.source === "yandex" || pl.source === "youtube" || pl.source === "soundcloud" || pl.source === "spotify";
                      const cnt = isRemote
                        ? (pl.count ?? 0)
                        : isShared
                        ? (state.sharedFolderTracks[pl.id]?.length ?? pl.trackCount ?? 0)
                        : (pl.trackIds || []).length;
                      return `
                        <div class="sb-item ${state.activePlaylistId === pl.id ? "active" : ""}" data-open-pl="${pl.id}">
                          <span class="sb-item-left">${isShared ? SVG.users : SVG.folder}<span class="sb-hide-collapsed" style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${escapeHtml(pl.title)}</span></span>
                          <span class="sb-count sb-hide-collapsed">${cnt}</span>
                        </div>
                      `;
                    })
                    .join("")
            }
          </div>
        </div>
      </div>

      <div class="vk-profile-card" id="sbVkCard" title="Подключённые музыкальные сервисы">
        ${
          primaryPhoto
            ? `<img class="sb-user-avatar" src="${escapeHtml(primaryPhoto)}" alt="" referrerpolicy="no-referrer" />`
            : `<span class="sb-user-avatar placeholder"><span class="online-dot ${connected.length > 0 ? "active" : ""}"></span></span>`
        }
        <div class="tr-meta sb-hide-collapsed" style="flex:1">
          <span style="font-size:13px;font-weight:650;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${
            connected.length > 0
              ? escapeHtml(primaryName || `Сервисов: ${connected.length}`)
              : "Подключить сервисы"
          }</span>
          ${
            connected.length > 0
              ? `<span class="sb-connected-logos">${connected.map((s) => renderProviderLogo(s, 14)).join("")}</span>`
              : `<span class="sb-connected-logos muted">${["vk", "yandex", "youtube", "soundcloud", "spotify"].map((s) => renderProviderLogo(s, 13)).join("")}</span>`
          }
        </div>
      </div>
    </aside>
  `;
}

function renderSingleTrackRowHtml(t, idx, { isCustomPl = false, isSharedPl = false, allowDelete = true, fromMix = false, ownedBadge = false } = {}) {
  const isCur = !state.currentItem?.isRadio && state.currentItem?.id === t.id;
  const isLiked = isTrackLiked(t);
  const inProv = Boolean(findInProviderLibrary(t));
  const canDelete = allowDelete && (isCustomPl || isSharedPl || t.source === "local" || (canToggleTrackInProvider(t) && inProv && !fromMix));
  const delTitle = isSharedPl ? "Убрать из общей папки" : isCustomPl ? "Убрать из плейлиста" : t.source === "local" ? "Удалить с устройства" : `Убрать из ${getSourceLabel(t.source)}`;

  return `
    <div class="track-row ${isCur ? "is-playing" : ""}" data-play-track="${escapeHtml(t.id)}" data-row-num="${String(idx + 1).padStart(2, "0")}" data-from-mix="${fromMix ? "1" : "0"}">
      <div class="tr-idx">${isCur ? renderEqWaves(state.isPlaying) : String(idx + 1).padStart(2, "0")}</div>
      <div class="tr-art">${t.cover ? renderCoverImg(t.cover) : SVG.music}</div>
      <div class="tr-meta">
        <span class="tr-title">${escapeHtml(t.title)}${getSourceBadgeHtml(t.source)}${ownedBadge ? `<span class="tr-owned-badge">У вас</span>` : ""}${isSharedPl && t.addedBy ? `<span class="tr-added-by">${escapeHtml(t.addedBy)}</span>` : ""}</span>
        <span class="tr-artist ${t.artist ? "artist-link" : ""}" ${t.artist ? `data-open-artist="${escapeHtml(t.artist)}" data-artist-src="${escapeHtml(t.source || "")}"` : ""}>${escapeHtml(t.artist)}</span>
      </div>
      <span class="tr-album">${escapeHtml(t.album || getSourceLabel(t.source))}</span>
      <div class="tr-actions">
        <button class="row-act-btn ${isLiked ? "liked" : ""}" data-like-track="${escapeHtml(t.id)}" title="${isLiked ? "Убрать из избранного" : "В избранное"}">${isLiked ? SVG.heartFill : SVG.heart}</button>
        ${t.canDownload !== false ? `<button class="row-act-btn dl" data-dl-track="${escapeHtml(t.id)}" title="Скачать трек">${SVG.download}</button>` : ""}
        <button class="row-act-btn ${inProv ? "liked" : ""}" data-add-pl-track="${escapeHtml(t.id)}" title="Добавить в медиатеку или папку">${SVG.plus}</button>
        ${canDelete ? `<button class="row-act-btn danger" data-del-track="${escapeHtml(t.id)}" title="${delTitle}">${SVG.trash}</button>` : ""}
      </div>
      <span class="tr-dur">${t.duration ? formatTime(t.duration) : "—:—"}</span>
    </div>
  `;
}

function renderTrackRowsHtml(tracks, opts = {}) {
  const { limit = 0 } = opts;
  const visible = limit > 0 ? tracks.slice(0, limit) : tracks;
  const hasMore = limit > 0 && tracks.length > visible.length;
  return `
    <div class="track-list" id="activeTrackList" data-total-tracks="${tracks.length}">
      ${visible.map((t, idx) => renderSingleTrackRowHtml(t, idx, opts)).join("")}
    </div>
    ${
      hasMore
        ? `<div class="track-list-sentinel" id="trackListSentinel" data-next-offset="${visible.length}">
             <button class="btn-glass" id="loadMoreTracksBtn" type="button" style="padding:8px 18px;font-size:12.5px">Показать ещё (${tracks.length - visible.length})</button>
           </div>`
        : ""
    }
  `;
}

// ============================================================================
// Overflow-Aware Seamless Marquee Engine (for Long Track Titles)
// ============================================================================
function applyMarqueeToElement(el, rawText) {
  if (!el) return;
  const val = String(rawText ?? el.getAttribute("data-marquee-text") ?? el.textContent ?? "").trim();
  el.setAttribute("data-marquee-text", val);
  el.classList.add("rt-marquee");
  el.classList.remove("is-scrolling");
  el.textContent = val;
  requestAnimationFrame(() => {
    if (!el.isConnected) return;
    const overflow = el.scrollWidth - el.clientWidth;
    if (overflow > 3 && el.clientWidth > 32) {
      const esc = escapeHtml(val);
      const dur = Math.max(7.5, Math.min(24, (el.scrollWidth + 44) / 36)).toFixed(2);
      el.style.setProperty("--mq-dur", `${dur}s`);
      el.innerHTML = `<span class="rt-marquee-track"><span>${esc}</span><span aria-hidden="true">${esc}</span></span>`;
      el.classList.add("is-scrolling");
    }
  });
}

function syncOverflowMarquees(root = document) {
  if (!root) return;
  root.querySelectorAll("[data-marquee-text]").forEach((el) => {
    const val = el.getAttribute("data-marquee-text") || "";
    if (el.dataset.mqLast === val && el.dataset.mqWidth === String(el.clientWidth)) return;
    el.dataset.mqLast = val;
    el.dataset.mqWidth = String(el.clientWidth);
    applyMarqueeToElement(el, val);
  });
}

function formatCompactCount(n) {
  const num = Number(n) || 0;
  if (num >= 1000000) return `${(num / 1000000).toFixed(1).replace(".", ",")}M`;
  if (num >= 1000) return `${(num / 1000).toFixed(1).replace(".", ",")}K`;
  return String(num);
}

// ============================================================================
// Synchronized Lyrics Engine (Yandex LRC + LRCLIB + VK fallback)
// ============================================================================
function isAnyLyricsVisible() {
  if (state.lyricsModalOpen) return true;
  if (state.fullPlayerOpen && state.fullPlayerQueueOpen && state.fullPlayerSheetTab === "lyrics") return true;
  if (!mobileLayout() && state.desktopDrawerOpen && state.desktopNpTab === "lyrics" && document.querySelector("#viewSlot .np-pane")) return true;
  return false;
}

function onTrackChangedForLyrics(track) {
  const tid = track?.id || "";
  if (state.lyricsTrackId !== tid) {
    state.lyricsTrackId = tid;
    state.lyricsActiveIdx = -1;
    state.lyricsUserScrollUntil = 0;
    state.lyricsData = lyricsClientCache.get(tid) || null;
    state.lyricsLoading = false;
  }
  if (isAnyLyricsVisible()) {
    ensureLyricsForCurrentTrack(false);
  }
}

async function ensureLyricsForCurrentTrack(force = false) {
  const cur = state.currentItem;
  if (!cur || cur.isRadio) {
    state.lyricsTrackId = "";
    state.lyricsData = null;
    state.lyricsLoading = false;
    refreshVisibleLyricsContainers();
    return;
  }
  const tid = cur.id;
  if (!force && lyricsClientCache.has(tid)) {
    state.lyricsTrackId = tid;
    state.lyricsData = lyricsClientCache.get(tid);
    state.lyricsLoading = false;
    refreshVisibleLyricsContainers();
    syncLyricsPlayback(true);
    return;
  }
  if (!force && state.lyricsLoading && state.lyricsTrackId === tid) return;

  const seq = ++lyricsReqSeq;
  state.lyricsTrackId = tid;
  state.lyricsLoading = true;
  state.lyricsData = null;
  state.lyricsActiveIdx = -1;
  refreshVisibleLyricsContainers();

  try {
    const res = await api.getLyrics({
      trackId: cur.id || "",
      source: cur.source || "",
      nativeId: cur.nativeId || "",
      artist: cur.artist || "",
      title: cur.title || "",
      album: cur.album || "",
      duration: Number(cur.duration || state.duration || 0),
      vkOwnerId: cur.vkOwnerId || null,
      vkAudioId: cur.vkAudioId || null,
      lyricsId: cur.lyricsId || null,
    });
    if (seq !== lyricsReqSeq) return;
    state.lyricsData = res;
    if (res?.found) lyricsClientCache.set(tid, res);
  } catch {
    if (seq !== lyricsReqSeq) return;
    state.lyricsData = {
      found: false,
      synced: false,
      lines: [],
      message: "Текст для этой песни пока не найден",
    };
  } finally {
    if (seq === lyricsReqSeq) {
      state.lyricsLoading = false;
      refreshVisibleLyricsContainers();
      syncLyricsPlayback(true);
    }
  }
}

function renderLyricsInnerHtml(compact = false) {
  const cur = state.currentItem;
  if (!cur || cur.isRadio) {
    return `<div class="lyrics-empty">${SVG.lyrics}<span>Выберите песню, чтобы увидеть её текст</span></div>`;
  }
  if (state.lyricsLoading && state.lyricsTrackId === cur.id) {
    return `<div class="lyrics-empty">${renderEqWaves(true)}<span>Ищем синхронизированный текст...</span></div>`;
  }
  const data = state.lyricsTrackId === cur.id ? state.lyricsData : lyricsClientCache.get(cur.id);
  if (!data) {
    return `<div class="lyrics-empty">${renderEqWaves(true)}<span>Загрузка текста...</span></div>`;
  }
  if (!data.found || !Array.isArray(data.lines) || data.lines.length === 0) {
    return `
      <div class="lyrics-empty">
        ${SVG.lyrics}
        <span>${escapeHtml(data.message || "Текст для этой песни пока не найден")}</span>
        <button class="btn-glass" data-retry-lyrics="1" type="button" style="padding:7px 14px;font-size:12px;margin-top:4px">${SVG.refresh}<span>Повторить поиск</span></button>
      </div>
    `;
  }
  const synced = Boolean(data.synced);
  const srcMap = {
    yandex: "Яндекс Музыка",
    spotify: "Spotify",
    lrclib: "LRCLIB",
    netease: "NetEase",
    genius: "Genius",
    vk: "VK Музыка",
  };
  const srcLabel = srcMap[data.source] || "RuzTune";
  return `
    ${data.lines
      .map((line, idx) => {
        const isActive = synced && idx === state.lyricsActiveIdx;
        const isPast = synced && state.lyricsActiveIdx >= 0 && idx < state.lyricsActiveIdx;
        const cls = synced
          ? `lyric-line ${isActive ? "active" : isPast ? "past" : ""}`
          : "lyric-line plain-mode";
        return `<div class="${cls}" data-lyric-idx="${idx}" ${synced ? `data-lyric-ms="${line.timeMs}"` : ""}>${escapeHtml(line.text)}</div>`;
      })
      .join("")}
    <div class="lyrics-source-foot">${synced ? "Синхронизированный текст" : "Текст песни"} • ${srcLabel}</div>
  `;
}

function bindLyricsScrollContainer(box) {
  if (!box) return;
  const pauseAutoScroll = () => {
    state.lyricsUserScrollUntil = Date.now() + 4500;
  };
  box.addEventListener("wheel", pauseAutoScroll, { passive: true });
  box.addEventListener("touchstart", pauseAutoScroll, { passive: true });
  box.addEventListener("touchmove", pauseAutoScroll, { passive: true });
  box.addEventListener("pointerdown", (e) => {
    if (!e.target.closest("[data-lyric-ms]")) pauseAutoScroll();
  });
  box.querySelectorAll("[data-lyric-ms]").forEach((lineEl) => {
    lineEl.addEventListener("click", () => {
      const ms = Number(lineEl.getAttribute("data-lyric-ms"));
      if (!Number.isFinite(ms)) return;
      seekToPosition(Math.max(0, ms / 1000));
      state.lyricsUserScrollUntil = 0;
      if (!state.isPlaying) {
        resumePlayback(true);
      }
      syncLyricsPlayback(true);
    });
  });
  box.querySelector("[data-retry-lyrics]")?.addEventListener("click", () => {
    if (state.currentItem) lyricsClientCache.delete(state.currentItem.id);
    ensureLyricsForCurrentTrack(true);
  });
}

function refreshVisibleLyricsContainers() {
  for (const [id, compact] of [
    ["mfpLyricsScroll", false],
    ["npLyricsScroll", true],
    ["modalLyricsScroll", false],
  ]) {
    const el = document.getElementById(id);
    if (!el) continue;
    el.innerHTML = renderLyricsInnerHtml(compact);
    bindLyricsScrollContainer(el);
  }
  requestAnimationFrame(() => syncLyricsPlayback(true));
}

function scrollActiveLyricIntoView(box, activeNode, instant = false) {
  if (!box || !activeNode) return;
  const boxRect = box.getBoundingClientRect();
  const nodeRect = activeNode.getBoundingClientRect();
  if (boxRect.height <= 0 || box.clientHeight <= 0) return;
  const nodeTopInContent = box.scrollTop + (nodeRect.top - boxRect.top);
  const anchorOffset = Math.max(24, box.clientHeight * 0.3 - nodeRect.height * 0.35);
  const maxScroll = Math.max(0, box.scrollHeight - box.clientHeight);
  const targetTop = Math.max(0, Math.min(maxScroll, nodeTopInContent - anchorOffset));
  box.scrollTo({ top: targetTop, behavior: instant ? "auto" : "smooth" });
}

function syncLyricsPlayback(forceScroll = false) {
  const cur = state.currentItem;
  if (!cur || cur.isRadio) return;
  const data = state.lyricsTrackId === cur.id ? state.lyricsData : lyricsClientCache.get(cur.id);
  if (!data || !data.synced || !Array.isArray(data.lines) || data.lines.length === 0) return;

  const posMs = Math.max(0, getCurrentPlaybackTime() * 1000 + 180);
  let nextIdx = -1;
  for (let i = 0; i < data.lines.length; i++) {
    if (data.lines[i].timeMs <= posMs) nextIdx = i;
    else break;
  }
  const changed = nextIdx !== state.lyricsActiveIdx;
  if (!changed && !forceScroll) return;
  state.lyricsActiveIdx = nextIdx;

  const allowAutoScroll = forceScroll || Date.now() >= state.lyricsUserScrollUntil;
  for (const id of ["mfpLyricsScroll", "npLyricsScroll", "modalLyricsScroll"]) {
    const box = document.getElementById(id);
    if (!box) continue;
    const nodes = box.querySelectorAll(".lyric-line");
    let activeNode = null;
    nodes.forEach((node, idx) => {
      const isActive = idx === nextIdx;
      const isPast = nextIdx >= 0 && idx < nextIdx;
      node.classList.toggle("active", isActive);
      node.classList.toggle("past", isPast);
      if (isActive) activeNode = node;
    });
    if (allowAutoScroll) {
      if (activeNode) {
        scrollActiveLyricIntoView(box, activeNode, forceScroll);
      } else if (forceScroll) {
        box.scrollTo({ top: 0, behavior: "auto" });
      }
    }
  }
}

function openDesktopLyricsModal() {
  const cur = state.currentItem;
  if (!cur || cur.isRadio) {
    showToast("Включите трек, чтобы посмотреть его текст");
    return;
  }
  state.lyricsModalOpen = !state.lyricsModalOpen;
  renderLyricsModal();
  if (state.lyricsModalOpen) ensureLyricsForCurrentTrack(false);
}

function renderLyricsModal() {
  const wrap = document.getElementById("lyricsModalBackdrop");
  if (!wrap) return;
  const cur = state.currentItem;
  const lyrBtn = document.getElementById("btnDockLyrics");
  if (!state.lyricsModalOpen || !cur || cur.isRadio) {
    state.lyricsModalOpen = false;
    wrap.classList.remove("open");
    wrap.setAttribute("aria-hidden", "true");
    wrap.innerHTML = "";
    if (lyrBtn) lyrBtn.classList.toggle("active", Boolean(state.desktopNpTab === "lyrics"));
    return;
  }
  if (lyrBtn) lyrBtn.classList.add("active");
  wrap.classList.add("open");
  wrap.setAttribute("aria-hidden", "false");
  wrap.innerHTML = `
    <div class="ios-modal lyrics-modal" role="dialog" aria-modal="true">
      <button class="modal-close-btn" id="closeLyricsModalBtn">${SVG.close}</button>
      <div class="lyrics-modal-hdr">
        <div class="lyrics-modal-art">${cur.cover ? renderCoverImg(cur.cover) : SVG.music}</div>
        <div class="tr-meta" style="flex:1">
          <div class="tr-title" style="font-size:16px" data-marquee-text="${escapeHtml(cur.title)}">${escapeHtml(cur.title)}</div>
          <div class="tr-artist artist-link" id="lyricsModalArtistBtn">${escapeHtml(cur.artist)}</div>
        </div>
      </div>
      <div class="lyrics-scroll" id="modalLyricsScroll">${renderLyricsInnerHtml(false)}</div>
    </div>
  `;
  wrap.querySelector("#closeLyricsModalBtn")?.addEventListener("click", () => {
    state.lyricsModalOpen = false;
    renderLyricsModal();
  });
  wrap.querySelector("#lyricsModalArtistBtn")?.addEventListener("click", () => {
    state.lyricsModalOpen = false;
    renderLyricsModal();
    handleArtistClick(cur.artist, cur.source || "");
  });
  wrap.onclick = (e) => {
    if (e.target === wrap) {
      state.lyricsModalOpen = false;
      renderLyricsModal();
    }
  };
  bindLyricsScrollContainer(wrap.querySelector("#modalLyricsScroll"));
  syncOverflowMarquees(wrap);
  requestAnimationFrame(() => syncLyricsPlayback(true));
}

// ============================================================================
// Multi-Artist Picker ("Исполнители") & Full Multi-Platform Artist Page
// ============================================================================
function splitArtistNamesJs(raw) {
  const normalized = String(raw || "")
    .replace(/\s+(?:feat\.?|ft\.?)\s+/gi, "\n")
    .replace(/\s+[×x&]\s+/gi, "\n")
    .replace(/[,;]/g, "\n");
  const out = [];
  const seen = new Set();
  for (const part of normalized.split("\n")) {
    const clean = part.trim().replace(/^[\(\[]+|[\)\]]+$/g, "").trim();
    if (!clean) continue;
    const key = clean.toLowerCase();
    if (!seen.has(key)) {
      seen.add(key);
      out.push(clean);
    }
  }
  if (out.length === 0 && String(raw || "").trim()) out.push(String(raw).trim());
  return out;
}

function handleArtistClick(artistStr, preferredSource = "") {
  const names = splitArtistNamesJs(artistStr);
  if (names.length === 0) return;
  if (names.length === 1) {
    if (state.fullPlayerOpen) closeMobileFullPlayer();
    openArtistPage(names[0], { preferredSource });
    return;
  }
  state.artistPicker = {
    names,
    preferredSource: preferredSource || "",
    avatars: {},
  };
  renderArtistPickerModal();
  api
    .getArtistAvatars(names, preferredSource || "")
    .then((res) => {
      if (!state.artistPicker) return;
      state.artistPicker.avatars = res.avatars || {};
      const wrap = document.getElementById("artistPickerModalBackdrop");
      if (!wrap) return;
      for (const [nm, url] of Object.entries(state.artistPicker.avatars)) {
        wrap.querySelectorAll("[data-pick-artist]").forEach((btn) => {
          if (btn.getAttribute("data-pick-artist") === nm && url) {
            const av = btn.querySelector(".artist-picker-avatar");
            if (av) av.innerHTML = renderCoverImg(url);
          }
        });
      }
    })
    .catch(() => {});
}

function renderArtistPickerModal() {
  const wrap = document.getElementById("artistPickerModalBackdrop");
  if (!wrap) return;
  if (!state.artistPicker) {
    wrap.classList.remove("open");
    wrap.setAttribute("aria-hidden", "true");
    wrap.innerHTML = "";
    return;
  }
  const { names, preferredSource, avatars } = state.artistPicker;
  wrap.classList.add("open");
  wrap.setAttribute("aria-hidden", "false");
  wrap.innerHTML = `
    <div class="ios-modal artist-picker-modal" role="dialog" aria-modal="true">
      <button class="modal-close-btn" id="closeArtistPickerBtn" aria-label="Закрыть">${SVG.close}</button>
      <h2 class="artist-picker-title">Исполнители</h2>
      <div class="artist-picker-list">
        ${names
          .map((nm) => {
            const av = avatars[nm];
            const initial = nm.slice(0, 1).toUpperCase();
            return `
              <button class="artist-picker-row" type="button" data-pick-artist="${escapeHtml(nm)}">
                <div class="artist-picker-avatar">${av ? renderCoverImg(av) : escapeHtml(initial)}</div>
                <span class="artist-picker-name">${escapeHtml(nm)}</span>
                <span style="color:var(--text-muted);display:inline-flex">${SVG.chevronRight}</span>
              </button>
            `;
          })
          .join("")}
      </div>
    </div>
  `;
  const closePicker = () => {
    state.artistPicker = null;
    renderArtistPickerModal();
  };
  wrap.querySelector("#closeArtistPickerBtn")?.addEventListener("click", closePicker);
  wrap.onclick = (e) => {
    if (e.target === wrap) closePicker();
  };
  wrap.querySelectorAll("[data-pick-artist]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const nm = btn.getAttribute("data-pick-artist");
      closePicker();
      if (state.fullPlayerOpen) closeMobileFullPlayer();
      if (nm) openArtistPage(nm, { preferredSource });
    });
  });
}

function isArtistSubscribed(name) {
  const key = String(name || "").trim().toLowerCase();
  const list = state.settings.subscribedArtists || [];
  return list.some((x) => String(x).trim().toLowerCase() === key);
}

function toggleArtistSubscription(name) {
  const clean = String(name || "").trim();
  if (!clean) return;
  const key = clean.toLowerCase();
  const cur = Array.isArray(state.settings.subscribedArtists) ? [...state.settings.subscribedArtists] : [];
  const exists = cur.some((x) => String(x).trim().toLowerCase() === key);
  state.settings.subscribedArtists = exists
    ? cur.filter((x) => String(x).trim().toLowerCase() !== key)
    : [clean, ...cur];
  persistSettings(true);
  showToast(exists ? `Вы отписались от ${clean}` : `Вы подписались на ${clean}`);
  renderApp(false);
}

async function openArtistPage(name, { preferredSource = "", source = "", artistId = "", pushHistory = true } = {}) {
  const clean = String(name || "").trim();
  if (!clean) return;
  if (state.tab !== "artist") {
    state.artistReturnTab = state.tab || "library";
    state.artistHistory = [];
  } else if (pushHistory && state.artistView?.queryName && state.artistView.queryName.toLowerCase() !== clean.toLowerCase()) {
    state.artistHistory.push({
      name: state.artistView.queryName,
      source: state.artistView.activeSource,
    });
    if (state.artistHistory.length > 12) state.artistHistory.shift();
  }
  const seq = ++artistReqSeq;
  state.tab = "artist";
  state.activePlaylistId = null;
  state.activeMixView = null;
  state.artistView = {
    queryName: clean,
    loading: true,
    error: "",
    availableSources: [],
    activeSource: source || preferredSource || "",
    pages: {},
    subview: "main", // "main" | "popular" | "releases" | "release"
    activeRelease: null,
    releaseTracks: [],
    releaseLoading: false,
  };
  renderApp(true);

  try {
    const res = await api.getArtistPage(clean, source || "", preferredSource || "", artistId || "");
    if (seq !== artistReqSeq) return;
    if (!res.found || !res.page) {
      state.artistView.loading = false;
      state.artistView.error = res.message || "Страница исполнителя не найдена на подключённых сервисах";
      renderApp(false);
      return;
    }
    state.artistView.loading = false;
    state.artistView.availableSources = res.availableSources || [];
    state.artistView.activeSource = res.activeSource || state.artistView.availableSources[0] || "";
    state.artistView.pages = res.pages || { [state.artistView.activeSource]: res.page };
    renderApp(false);
  } catch (err) {
    if (seq !== artistReqSeq) return;
    state.artistView.loading = false;
    state.artistView.error = err.message || "Не удалось загрузить страницу исполнителя";
    renderApp(false);
  }
}

async function openArtistRelease(releaseObj) {
  if (!state.artistView || !releaseObj) return;
  state.artistView.subview = "release";
  state.artistView.activeRelease = releaseObj;
  state.artistView.releaseTracks = [];
  state.artistView.releaseLoading = true;
  renderApp(true);

  try {
    const res = await api.getArtistReleaseTracks({
      source: releaseObj.source || state.artistView.activeSource,
      releaseId: String(releaseObj.id || ""),
      vkOwnerId: Number(releaseObj.vkOwnerId || 0),
      vkAlbumId: Number(releaseObj.vkAlbumId || 0),
      accessKey: releaseObj.accessKey || "",
      artist: releaseObj.artist || state.artistView.queryName || "",
      title: releaseObj.title || "",
    });
    if (!state.artistView || state.artistView.activeRelease?.id !== releaseObj.id) return;
    state.artistView.releaseTracks = res.tracks || [];
  } catch (err) {
    showToast(`Релиз: ${err.message}`);
  } finally {
    if (state.artistView && state.artistView.activeRelease?.id === releaseObj.id) {
      state.artistView.releaseLoading = false;
      renderApp(false);
    }
  }
}

function getReleaseKindLabel(kind) {
  if (kind === "album") return "Альбом";
  if (kind === "ep") return "EP";
  if (kind === "compilation") return "Сборник";
  return "Сингл";
}

function renderReleaseCardHtml(rel, idx, groupTag) {
  const meta = [rel.year || "", getReleaseKindLabel(rel.kind)].filter(Boolean).join(" • ");
  return `
    <div class="release-card" data-open-release-grp="${groupTag}" data-open-release-idx="${idx}">
      <div class="release-card-cover">${rel.cover ? renderCoverImg(rel.cover) : SVG.disc}</div>
      <div class="release-card-title">${escapeHtml(rel.title)}</div>
      <div class="release-card-meta">${escapeHtml(meta || rel.artist || "")}</div>
    </div>
  `;
}

function renderArtistView(animate = true) {
  const av = state.artistView;
  if (!av) {
    state.tab = "library";
    return renderLibraryView(animate);
  }
  const page = av.pages?.[av.activeSource] || null;
  const queueForPane =
    av.subview === "release" && av.releaseTracks?.length > 0
      ? av.releaseTracks
      : page?.popularTracks || [];

  if (av.loading) {
    return `
      <section class="glass-panel ${animate ? "view-animate" : ""}">
        <div style="display:flex;align-items:center;gap:12px;margin-bottom:20px">
          <button class="artist-back-btn solid" id="artistBackBtn" aria-label="Назад">${SVG.back}</button>
          <div>
            <h1 class="ios-large-title">${escapeHtml(av.queryName)}</h1>
          </div>
        </div>
        <div class="empty-state">
          ${renderEqWaves(true)}
          <div class="empty-title" style="margin-top:8px">Загружаем страницу исполнителя...</div>
          <p class="empty-desc">Проверяем подключённые сервисы, популярные треки и релизы.</p>
        </div>
      </section>
      ${renderRightNowPlayingPane(queueForPane)}
    `;
  }

  if (av.error || !page) {
    return `
      <section class="glass-panel ${animate ? "view-animate" : ""}">
        <div style="display:flex;align-items:center;gap:12px;margin-bottom:20px">
          <button class="artist-back-btn solid" id="artistBackBtn" aria-label="Назад">${SVG.back}</button>
          <h1 class="ios-large-title">${escapeHtml(av.queryName)}</h1>
        </div>
        <div class="empty-state">
          <div class="empty-icon-wrap">${SVG.user}</div>
          <div class="empty-title">Страница не найдена</div>
          <p class="empty-desc">${escapeHtml(av.error || "Страница исполнителя не найдена на подключённых сервисах.")}</p>
          <div class="cta-group">
            <button class="btn-lime" id="artistFallbackSearchBtn" type="button">${SVG.search}<span>Искать треки «${escapeHtml(av.queryName)}»</span></button>
            <button class="btn-glass" id="artistOpenAuthBtn" type="button">${SVG.link}<span>Подключить сервисы</span></button>
          </div>
        </div>
      </section>
      ${renderRightNowPlayingPane([])}
    `;
  }

  const art = page.artist || { name: av.queryName };
  const popular = page.popularTracks || [];
  const releases = page.releases || [];
  const compilations = page.compilations || [];
  const appearsOn = page.appearsOn || [];
  const similar = page.similarArtists || [];
  const latest = page.latestRelease || null;
  // STRICT RULE: Show platform switcher ONLY when artist has pages on 2+ connected services!
  const showPlatformSwitcher = (av.availableSources || []).length > 1;
  const platformBarHtml = showPlatformSwitcher
    ? `
      <div class="artist-platform-bar">
        ${av.availableSources
          .map(
            (src) => `
              <button class="artist-plat-pill ${src === av.activeSource ? "active" : ""}" type="button" data-artist-switch-src="${src}">
                ${renderProviderLogo(src, 15)}
                <span>${escapeHtml(getSourceLabel(src))}</span>
              </button>
            `
          )
          .join("")}
      </div>
    `
    : "";

  // Sub-view: Single Release Tracklist
  if (av.subview === "release" && av.activeRelease) {
    const rel = av.activeRelease;
    const relMeta = [getReleaseKindLabel(rel.kind), rel.year || "", av.releaseTracks.length ? `${av.releaseTracks.length} трек(ов)` : ""].filter(Boolean).join(" • ");
    return `
      <section class="glass-panel ${animate ? "view-animate" : ""}">
        <div style="display:flex;align-items:center;justify-content:space-between;gap:12px;margin-bottom:16px">
          <div style="display:flex;align-items:center;gap:12px;min-width:0">
            <button class="artist-back-btn solid" id="artistSubBackBtn" aria-label="К исполнителю">${SVG.back}</button>
            <span style="font-size:16px;font-weight:800;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${escapeHtml(art.name)}</span>
          </div>
          ${renderProviderLogo(rel.source || av.activeSource, 20)}
        </div>

        <div class="release-detail-hdr">
          <div class="release-detail-cover">${rel.cover ? renderCoverImg(rel.cover) : SVG.disc}</div>
          <div style="flex:1;min-width:200px;display:flex;flex-direction:column;gap:8px">
            <div class="ios-eyebrow" style="margin:0">${escapeHtml(relMeta || "РЕЛИЗ")}</div>
            <h1 style="font-size:24px;font-weight:850;letter-spacing:-0.02em;line-height:1.15">${escapeHtml(rel.title)}</h1>
            <div style="font-size:13.5px;color:var(--text-secondary)">${escapeHtml(rel.artist || art.name)}</div>
            <div class="cta-group" style="margin-top:4px">
              <button class="btn-lime" id="playReleaseAllBtn" type="button">${SVG.play}<span>Слушать</span></button>
              <button class="btn-glass" id="shuffleReleaseBtn" type="button">${SVG.shuffle}<span>Перемешать</span></button>
            </div>
          </div>
        </div>

        ${
          av.releaseLoading
            ? `<div class="empty-state">${renderEqWaves(true)}<p class="empty-desc" style="margin-top:8px">Загружаем треки релиза...</p></div>`
            : av.releaseTracks.length === 0
            ? `<div class="empty-state"><div class="empty-title">Треки релиза недоступны</div><p class="empty-desc">Не удалось получить список треков этого релиза на сервисе.</p></div>`
            : renderTrackRowsHtml(av.releaseTracks, { allowDelete: false })
        }
      </section>
      ${renderRightNowPlayingPane(av.releaseTracks)}
    `;
  }

  // Sub-view: All Popular Tracks
  if (av.subview === "popular") {
    return `
      <section class="glass-panel ${animate ? "view-animate" : ""}">
        <div style="display:flex;align-items:center;justify-content:space-between;gap:12px;margin-bottom:16px">
          <div style="display:flex;align-items:center;gap:12px">
            <button class="artist-back-btn solid" id="artistSubBackBtn" aria-label="К исполнителю">${SVG.back}</button>
            <div>
              <div class="ios-eyebrow" style="margin:0">${escapeHtml(art.name)}</div>
              <h1 class="ios-large-title">Популярное</h1>
            </div>
          </div>
          <button class="btn-lime" id="artistPlayAllBtn" type="button">${SVG.play}<span>Слушать всё</span></button>
        </div>
        ${renderTrackRowsHtml(popular, { allowDelete: false })}
      </section>
      ${renderRightNowPlayingPane(popular)}
    `;
  }

  // Sub-view: Full Releases Catalog ("Релизы" — PDF Page 14: Альбомы, Синглы и EP, Сборники)
  if (av.subview === "releases") {
    const albumsOnly = releases.filter((r) => r.kind === "album");
    const singlesAndEps = releases.filter((r) => r.kind !== "album");
    return `
      <section class="glass-panel ${animate ? "view-animate" : ""}">
        <div style="display:flex;align-items:center;justify-content:space-between;gap:12px;margin-bottom:14px">
          <div style="display:flex;align-items:center;gap:12px">
            <button class="artist-back-btn solid" id="artistSubBackBtn" aria-label="К исполнителю">${SVG.back}</button>
            <div>
              <div class="ios-eyebrow" style="margin:0">${escapeHtml(art.name)}</div>
              <h1 class="ios-large-title">Релизы</h1>
            </div>
          </div>
          ${platformBarHtml}
        </div>

        ${
          albumsOnly.length > 0
            ? `
              <div class="artist-section" style="margin-top:10px">
                <div class="artist-section-hdr"><span class="artist-section-title">Альбомы</span></div>
                <div class="releases-grid">
                  ${albumsOnly.map((r) => renderReleaseCardHtml(r, releases.indexOf(r), "releases")).join("")}
                </div>
              </div>
            `
            : ""
        }

        ${
          singlesAndEps.length > 0
            ? `
              <div class="artist-section">
                <div class="artist-section-hdr"><span class="artist-section-title">Синглы и EP</span></div>
                <div class="releases-grid">
                  ${singlesAndEps.map((r) => renderReleaseCardHtml(r, releases.indexOf(r), "releases")).join("")}
                </div>
              </div>
            `
            : ""
        }

        ${
          compilations.length > 0
            ? `
              <div class="artist-section">
                <div class="artist-section-hdr"><span class="artist-section-title">Сборники</span></div>
                <div class="releases-grid">
                  ${compilations.map((r, i) => renderReleaseCardHtml(r, i, "compilations")).join("")}
                </div>
              </div>
            `
            : ""
        }

        ${
          releases.length === 0 && compilations.length === 0
            ? `<div class="empty-state"><div class="empty-title">Релизов пока нет</div></div>`
            : ""
        }
      </section>
      ${renderRightNowPlayingPane(popular)}
    `;
  }

  // Main Artist Page (PDF Pages 11-13)
  const subbed = isArtistSubscribed(art.name);
  const bgUrl = art.banner || art.avatar || "";
  const heroSubParts = [];
  if (art.plays > 0) heroSubParts.push(`${formatCompactCount(art.plays)} прослуш.`);
  if (art.followers > 0) heroSubParts.push(`${formatCompactCount(art.followers)} слуш.`);
  if (art.trackCount > 0) heroSubParts.push(`${art.trackCount} трек(ов)`);
  heroSubParts.push(getSourceLabel(av.activeSource));

  return `
    <section class="glass-panel ${animate ? "view-animate" : ""}">
      <div class="artist-hero">
        ${bgUrl ? `<div class="artist-hero-bg" style="background-image:url('${escapeHtml(bgUrl.replace(/'/g, "\\'"))}')"></div>` : ""}
        <div class="artist-hero-scrim"></div>

        <div class="artist-hero-top">
          <button class="artist-back-btn" id="artistBackBtn" aria-label="Назад">${SVG.back}</button>
          ${platformBarHtml}
        </div>

        <div class="artist-hero-bottom">
          <div class="artist-hero-identity">
            <h1 class="artist-hero-name">${escapeHtml(art.name)}</h1>
            <div class="artist-hero-sub">
              ${renderProviderLogo(av.activeSource, 15)}
              <span>${escapeHtml(heroSubParts.join(" • "))}</span>
            </div>
            <div class="artist-hero-actions">
              <button class="artist-sub-btn ${subbed ? "subscribed" : ""}" id="artistSubscribeBtn" type="button">
                ${subbed ? SVG.checkCurrent : SVG.plus}
                <span>${subbed ? "Вы подписаны" : "Подписаться"}</span>
              </button>
            </div>
          </div>
          <button class="artist-play-fab" id="artistPlayAllBtn" type="button" title="Включить популярные треки">${SVG.play}</button>
        </div>
      </div>

      ${
        popular.length > 0
          ? `
            <div class="artist-section">
              <div class="artist-section-hdr">
                <span class="artist-section-title clickable" id="artistOpenPopularBtn">Популярное ${SVG.chevronRight}</span>
              </div>
              ${renderTrackRowsHtml(popular.slice(0, 5), { allowDelete: false })}
            </div>
          `
          : ""
      }

      ${
        latest
          ? `
            <div class="artist-section">
              <div class="artist-section-hdr">
                <span class="artist-section-title">Последний релиз</span>
              </div>
              <div class="artist-latest-card" id="artistLatestReleaseCard">
                <div class="artist-latest-cover">${latest.cover ? renderCoverImg(latest.cover) : SVG.disc}</div>
                <div class="tr-meta" style="flex:1;gap:3px">
                  <div style="font-size:16px;font-weight:800;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${escapeHtml(latest.title)}</div>
                  <div style="font-size:13px;color:var(--text-secondary);white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${escapeHtml(latest.artist || art.name)}</div>
                  <div style="font-size:12px;color:var(--text-muted)">${escapeHtml([latest.year || "", getReleaseKindLabel(latest.kind)].filter(Boolean).join(" • "))}</div>
                </div>
                <span style="color:var(--text-muted);display:inline-flex">${SVG.chevronRight}</span>
              </div>
            </div>
          `
          : ""
      }

      ${
        releases.length > 0 || compilations.length > 0
          ? `
            <div class="artist-section">
              <div class="artist-section-hdr">
                <span class="artist-section-title clickable" id="artistOpenReleasesBtn">Релизы ${SVG.chevronRight}</span>
              </div>
              <div class="artist-shelf">
                ${releases.slice(0, 14).map((r, i) => renderReleaseCardHtml(r, i, "releases")).join("")}
                ${releases.length === 0 ? compilations.slice(0, 10).map((r, i) => renderReleaseCardHtml(r, i, "compilations")).join("") : ""}
              </div>
            </div>
          `
          : ""
      }

      ${
        appearsOn.length > 0
          ? `
            <div class="artist-section">
              <div class="artist-section-hdr">
                <span class="artist-section-title">Участие в релизах</span>
              </div>
              <div class="artist-shelf">
                ${appearsOn.slice(0, 14).map((r, i) => renderReleaseCardHtml(r, i, "appearsOn")).join("")}
              </div>
            </div>
          `
          : ""
      }

      ${
        similar.length > 0
          ? `
            <div class="artist-section">
              <div class="artist-section-hdr">
                <span class="artist-section-title">Вам могут понравиться</span>
              </div>
              <div class="artist-shelf">
                ${similar
                  .map(
                    (sa) => `
                      <div class="similar-artist-card" data-open-similar-name="${escapeHtml(sa.name)}" data-open-similar-src="${escapeHtml(sa.source || av.activeSource)}" data-open-similar-id="${escapeHtml(sa.id || "")}">
                        <div class="similar-artist-avatar">${sa.avatar ? renderCoverImg(sa.avatar) : escapeHtml(sa.name.slice(0, 1).toUpperCase())}</div>
                        <div class="similar-artist-name">${escapeHtml(sa.name)}</div>
                      </div>
                    `
                  )
                  .join("")}
              </div>
            </div>
          `
          : ""
      }
    </section>
    ${renderRightNowPlayingPane(popular)}
  `;
}

function toggleDesktopDrawer(tabName) {
  if (mobileLayout()) return;
  if (state.desktopDrawerOpen && state.desktopNpTab === tabName) {
    state.desktopDrawerOpen = false;
  } else {
    state.desktopDrawerOpen = true;
    state.desktopNpTab = tabName;
  }
  const np = document.querySelector("#viewSlot .np-pane");
  if (np) {
    np.classList.toggle("open", state.desktopDrawerOpen);
    updateRightNowPlayingPaneInPlace(true);
  }
  updateDockInPlace();
  if (state.desktopDrawerOpen && tabName === "lyrics") {
    ensureLyricsForCurrentTrack(false);
  }
}

function renderRightNowPlayingPane(listForQueue) {
  const cur = state.currentItem;
  const isRadio = Boolean(cur?.isRadio);
  const showLyricsTab = !isRadio && state.desktopNpTab === "lyrics";

  return `
    <aside class="np-pane ${state.desktopDrawerOpen ? "open" : ""}" data-np-id="${escapeHtml(cur?.id || "")}" data-np-tab="${showLyricsTab ? "lyrics" : "queue"}">
      <div style="display:flex;align-items:center;justify-content:space-between;gap:8px">
        <span style="font-size:13px;font-weight:700;color:var(--text-primary)">${isRadio ? "Прямой эфир" : showLyricsTab ? "Текст песни" : "Сейчас играет"}</span>
        <div style="display:inline-flex;align-items:center;gap:6px">
          <span style="font-size:11px;font-weight:600;color:${isRadio ? "var(--accent)" : "var(--text-muted)"};display:inline-flex;align-items:center;gap:5px">
            ${isRadio ? `<span class="live-dot"></span>LIVE` : cur ? getSourceLabel(cur.source) : ""}
          </span>
          <button class="np-close-btn" id="npCloseDrawerBtn" type="button" title="Скрыть панель">${SVG.close}</button>
        </div>
      </div>

      <div class="np-squircle-art ${cur && state.isPlaying ? "playing" : ""}" style="${isRadio && cur.accent ? `background:${cur.accent}` : ""}">
        ${
          cur && cur.cover
            ? renderCoverImg(cur.cover)
            : `<div style="display:flex;flex-direction:column;align-items:center;gap:10px;opacity:0.75">${isRadio ? SVG.radio : SVG.musicLg}<span style="font-size:12px;font-weight:600">${isRadio ? escapeHtml(cur.title) : "RuzTune"}</span></div>`
        }
        ${cur ? `<div class="np-art-wave-overlay">${renderEqWaves(state.isPlaying)}</div>` : ""}
      </div>

      <div style="display:flex;align-items:center;justify-content:space-between;gap:8px">
        <div class="tr-meta" style="flex:1">
          <div style="font-size:16.5px;font-weight:800;letter-spacing:-0.02em" data-marquee-text="${escapeHtml(cur ? cur.title : "Ничего не играет")}">${cur ? escapeHtml(cur.title) : "Ничего не играет"}</div>
          <div class="${cur && !isRadio ? "artist-link" : ""}" style="font-size:13px;color:var(--text-secondary);white-space:nowrap;overflow:hidden;text-overflow:ellipsis" ${cur && !isRadio ? `data-np-artist="${escapeHtml(cur.artist)}" data-np-src="${escapeHtml(cur.source || "")}"` : ""}>${cur ? escapeHtml(cur.artist) : "Выберите трек или радио"}</div>
        </div>
        ${cur && !isRadio ? `<button class="row-act-btn dl" data-dl-track="${cur.id}" title="Скачать на компьютер">${SVG.download}</button>` : ""}
      </div>

      <div class="queue-card ${showLyricsTab ? "is-lyrics" : ""}">
        ${
          !isRadio
            ? `
              <div class="np-tab-bar">
                <button class="np-tab-btn ${!showLyricsTab ? "active" : ""}" type="button" data-np-switch="queue">Очередь</button>
                <button class="np-tab-btn ${showLyricsTab ? "active" : ""}" type="button" data-np-switch="lyrics">Текст</button>
                ${cur ? `<button class="np-expand-lyrics-btn" type="button" id="npExpandLyricsBtn" title="Открыть текст по центру экрана">${SVG.expand}</button>` : ""}
              </div>
            `
            : `<div style="font-size:11.5px;font-weight:700;color:var(--text-muted);margin:0 0 4px">Другие станции</div>`
        }
        ${
          showLyricsTab
            ? `<div class="np-lyrics-box"><div class="lyrics-scroll compact" id="npLyricsScroll">${renderLyricsInnerHtml(true)}</div></div>`
            : isRadio
            ? state.radioStations
                .filter((s) => s.id !== cur.id)
                .slice(0, 8)
                .map((s) => `<div style="display:flex;justify-content:space-between;align-items:center;gap:8px;padding:7px 8px;border-radius:9px;cursor:pointer" data-play-radio="${s.id}"><span style="font-size:12.5px;font-weight:500;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${escapeHtml(s.name)}</span><span style="font-size:10.5px;color:var(--accent)">LIVE</span></div>`)
                .join("")
            : listForQueue.length <= 1
            ? `<div style="font-size:12px;color:var(--text-muted);margin-top:4px">Очередь обновится при воспроизведении списка.</div>`
            : listForQueue
                .filter((t) => t.id !== cur?.id)
                .slice(0, 12)
                .map((t) => `<div style="display:flex;justify-content:space-between;align-items:center;gap:8px;padding:7px 8px;border-radius:9px;cursor:pointer" data-play-track="${t.id}"><span style="font-size:12.5px;font-weight:500;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${escapeHtml(t.title)}</span><span style="font-size:11px;color:var(--text-muted)">${t.duration ? formatTime(t.duration) : ""}</span></div>`)
                .join("")
        }
      </div>
    </aside>
  `;
}

function bindRightNowPlayingPaneEvents(npEl, queue) {
  if (!npEl) return;
  npEl.querySelector("#npCloseDrawerBtn")?.addEventListener("click", () => {
    state.desktopDrawerOpen = false;
    npEl.classList.remove("open");
    updateDockInPlace();
  });
  npEl.querySelector("[data-np-artist]")?.addEventListener("click", (e) => {
    e.stopPropagation();
    const a = e.currentTarget.getAttribute("data-np-artist") || "";
    const s = e.currentTarget.getAttribute("data-np-src") || "";
    if (a) handleArtistClick(a, s);
  });
  npEl.querySelectorAll("[data-np-switch]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const nextTab = btn.getAttribute("data-np-switch");
      if (state.desktopNpTab === nextTab) return;
      state.desktopNpTab = nextTab;
      updateRightNowPlayingPaneInPlace(true);
      updateDockInPlace();
      if (nextTab === "lyrics") ensureLyricsForCurrentTrack(false);
    });
  });
  npEl.querySelector("#npExpandLyricsBtn")?.addEventListener("click", () => {
    if (!state.currentItem || state.currentItem.isRadio) return;
    state.lyricsModalOpen = true;
    renderLyricsModal();
    ensureLyricsForCurrentTrack(false);
  });
  npEl.querySelectorAll("[data-dl-track]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const tr = getAllTracksMap().get(btn.getAttribute("data-dl-track"));
      if (tr) downloadTrackToPC(tr);
    });
  });
  npEl.querySelectorAll("[data-play-track]").forEach((el) => {
    el.addEventListener("click", () => {
      const id = el.getAttribute("data-play-track");
      const tr = queue.find((t) => t.id === id) || getAllTracksMap().get(id);
      if (tr) playTrack(tr, queue, Boolean(state.activeMixView));
    });
  });
  npEl.querySelectorAll("[data-play-radio]").forEach((el) => {
    el.addEventListener("click", () => {
      const st = state.radioStations.find((s) => s.id === el.getAttribute("data-play-radio"));
      if (st) playRadioStation(st);
    });
  });
  bindLyricsScrollContainer(npEl.querySelector("#npLyricsScroll"));
  syncOverflowMarquees(npEl);
  if (state.desktopNpTab === "lyrics") requestAnimationFrame(() => syncLyricsPlayback(true));
}

function updateRightNowPlayingPaneInPlace(forceRebuild = false) {
  const oldNp = document.querySelector("#viewSlot .np-pane");
  if (!oldNp || mobileLayout()) return;
  const cur = state.currentItem;
  const prevNpId = oldNp.getAttribute("data-np-id") || "";
  const prevNpTab = oldNp.getAttribute("data-np-tab") || "queue";
  const curNpId = cur?.id || "";
  const curNpTab = !cur?.isRadio && state.desktopNpTab === "lyrics" ? "lyrics" : "queue";
  if (!forceRebuild && prevNpId === curNpId && prevNpId !== "" && prevNpTab === curNpTab) {
    const art = oldNp.querySelector(".np-squircle-art");
    if (art) art.classList.toggle("playing", state.isPlaying);
    const eq = oldNp.querySelector(".np-art-wave-overlay .eq-waves");
    if (eq) {
      eq.classList.toggle("playing", state.isPlaying);
      eq.classList.toggle("paused", !state.isPlaying);
    }
    return;
  }
  const queue =
    state.tab === "search"
      ? getCombinedSearchTracks()
      : state.tab === "artist"
      ? state.artistView?.subview === "release"
        ? state.artistView.releaseTracks || []
        : state.artistView?.pages?.[state.artistView?.activeSource]?.popularTracks || []
      : getDisplayedTracks();
  const tmp = document.createElement("div");
  tmp.innerHTML = renderRightNowPlayingPane(queue);
  const nextNp = tmp.firstElementChild;
  if (nextNp) {
    nextNp.setAttribute("data-np-id", curNpId);
    oldNp.replaceWith(nextNp);
    bindRightNowPlayingPaneEvents(nextNp, queue);
  }
}

function renderLibraryView(animate = true) {
  const list = getDisplayedTracks();
  const activeCustomPl = state.customPlaylists.find((p) => p.id === state.activePlaylistId);
  const activeVkPl = state.vkPlaylists.find((p) => p.id === state.activePlaylistId);
  const activeProvPl = [...state.ymPlaylists, ...state.ytPlaylists, ...state.scPlaylists, ...state.spPlaylists].find((p) => p.id === state.activePlaylistId);
  const activeMix = state.activeMixView;
  const activePl = activeCustomPl || activeVkPl || activeProvPl;
  const isSharedPl = Boolean(activeCustomPl && activeCustomPl.source === "shared");

  const heading = activeMix
    ? activeMix.title
    : activePl
    ? activePl.title
    : state.filter === "liked"
    ? "Мне нравится"
    : state.filter === "local"
    ? "Папка RuzTune"
    : state.filter === "vk"
    ? "VK Музыка"
    : state.filter === "yandex"
    ? "Яндекс Музыка"
    : state.filter === "youtube"
    ? "YouTube Music"
    : state.filter === "soundcloud"
    ? "SoundCloud"
    : state.filter === "spotify"
    ? "Spotify"
    : "Коллекция";

  const isLoadingPl =
    (state.vkPlaylistLoading && state.vkPlaylistLoading === state.activePlaylistId) ||
    (state.providerPlaylistLoading && state.providerPlaylistLoading === state.activePlaylistId) ||
    (state.sharedFolderLoading && state.sharedFolderLoading === state.activePlaylistId && list.length === 0);
  const totalSec = list.reduce((acc, t) => acc + (t.duration || 0), 0);
  const hours = Math.floor(totalSec / 3600);
  const mins = Math.floor((totalSec % 3600) / 60);
  const timeTxt = hours > 0 ? `${hours} ч ${mins} мин` : mins > 0 ? `${mins} мин` : "";
  const membersArr = isSharedPl ? (activeCustomPl.members || []) : [];
  const membersStr = membersArr.length > 0 ? ` • Участники: ${membersArr.slice(0, 4).join(", ")}${membersArr.length > 4 ? ` +${membersArr.length - 4}` : ""}` : "";
  const subtitle = isLoadingPl
    ? (isSharedPl ? "Синхронизируем общую папку и подгружаем треки..." : "Загружаем треки плейлиста...")
    : activeMix
    ? `${list.length} трек(ов)`
    : isSharedPl
    ? `${list.length} трек(ов)${timeTxt ? ` • ${timeTxt}` : ""}${membersStr}`
    : list.length === 0
    ? "Подключите музыкальные сервисы или добавьте аудиофайлы"
    : `${list.length} трек(ов)${timeTxt ? ` • ${timeTxt}` : ""}`;

  const connectedAny = getConnectedSources().length > 0;
  let contentHtml = "";
  if (isLoadingPl) {
    contentHtml = `<div class="empty-state">${renderEqWaves(true, true)}<div class="empty-title">${isSharedPl ? "Синхронизация общей папки..." : "Загрузка треков плейлиста..."}</div></div>`;
  } else if (list.length === 0) {
    contentHtml = `
      <div class="empty-state">
        <div class="empty-icon-wrap">${isSharedPl ? SVG.users : SVG.musicLg}</div>
        <div class="empty-title">${activePl ? `${isSharedPl ? "Общая папка" : "Плейлист"} «${escapeHtml(activePl.title)}» пуст` : "Коллекция пока пуста"}</div>
        <p class="empty-desc">${
          isSharedPl
            ? "Нажмите «+» на любом треке, чтобы добавить его в эту общую папку — все участники сразу его увидят."
            : "Подключите VK, Яндекс Музыку, YouTube Music, SoundCloud или Spotify, либо добавьте треки с устройства."
        }</p>
        <div class="cta-group" style="margin-top:6px">
          ${isSharedPl ? `<button class="btn-lime" id="emptyShareFolderBtn">${SVG.users}<span>Пригласить друга</span></button>` : ""}
          ${!isSharedPl ? `<button class="btn-lime" id="emptyVkConnectBtn">${SVG.link}<span>${connectedAny ? "Управление сервисами" : "Подключить сервисы"}</span></button>` : ""}
          ${!isSharedPl ? `<button class="btn-glass" id="emptyAddFilesBtn">${SVG.plus}<span>Добавить аудио</span></button>` : ""}
        </div>
      </div>
    `;
  } else {
    contentHtml = renderTrackRowsHtml(list, {
      isCustomPl: Boolean(activeCustomPl && !isSharedPl),
      isSharedPl,
      allowDelete: !activeMix,
      fromMix: Boolean(activeMix),
      limit: state.renderedTrackLimit,
    });
  }

  const allCount = getAllLibraryTracks().length;
  const likedCount = getDeduplicatedLikedCount();

  return `
    <section class="glass-panel ${animate ? "view-animate" : ""}">
      <div class="panel-header">
        <div>
          ${isSharedPl ? `<div class="ios-eyebrow">Общая папка • ${Math.max(1, membersArr.length)} участн.</div>` : ""}
          <h1 class="ios-large-title">${escapeHtml(heading)}</h1>
          <p class="ios-subtitle">${escapeHtml(subtitle)}</p>
        </div>
        <div class="cta-group">
          ${activePl || activeMix ? `<button class="btn-glass" id="backFromPlBtn">${SVG.back}<span>Назад</span></button>` : ""}
          <button class="btn-lime" id="libPlayAllBtn" ${list.length === 0 ? "disabled" : ""}>${SVG.play}<span>Слушать</span></button>
          <button class="btn-glass" id="libShuffleBtn" ${list.length === 0 ? "disabled" : ""}>${SVG.shuffle}<span>Перемешать</span></button>
          ${
            isSharedPl
              ? `<button class="btn-glass" id="shareFolderInviteBtn">${SVG.users}<span>Пригласить</span></button>
                 <button class="btn-glass ${state.sharedFolderLoading === activeCustomPl.id ? "is-spinning" : ""}" id="refreshSharedFolderBtn" title="Обновить треки из облака">${SVG.refresh}<span>Обновить</span></button>`
              : activeCustomPl
              ? `<button class="btn-glass" id="convertToSharedBtn" title="Сделать папку общей и получить ссылку">${SVG.users}<span>Пригласить</span></button>`
              : `<button class="btn-glass" id="libAddFilesBtn">${SVG.plus}<span>Добавить аудио</span></button>`
          }
        </div>
      </div>

      ${
        !activePl && !activeMix
          ? `
            <div class="chips">
              <button class="chip ${state.filter === "all" ? "active" : ""}" data-filter="all">Все треки (${allCount})</button>
              ${state.vkUser || state.vkTracks.length > 0 ? `<button class="chip chip-with-logo ${state.filter === "vk" ? "active" : ""}" data-filter="vk">${renderProviderLogo("vk", 15)}<span>VK (${state.vkTracks.length})</span></button>` : ""}
              ${state.ymUser || state.ymTracks.length > 0 ? `<button class="chip chip-with-logo ${state.filter === "yandex" ? "active" : ""}" data-filter="yandex">${renderProviderLogo("yandex", 15)}<span>Яндекс (${state.ymTracks.length})</span></button>` : ""}
              ${state.ytUser || state.ytTracks.length > 0 ? `<button class="chip chip-with-logo ${state.filter === "youtube" ? "active" : ""}" data-filter="youtube">${renderProviderLogo("youtube", 15)}<span>YouTube (${state.ytTracks.length})</span></button>` : ""}
              ${state.scUser || state.scTracks.length > 0 ? `<button class="chip chip-with-logo ${state.filter === "soundcloud" ? "active" : ""}" data-filter="soundcloud">${renderProviderLogo("soundcloud", 15)}<span>SoundCloud (${state.scTracks.length})</span></button>` : ""}
              ${state.spUser || state.spTracks.length > 0 ? `<button class="chip chip-with-logo ${state.filter === "spotify" ? "active" : ""}" data-filter="spotify">${renderProviderLogo("spotify", 15)}<span>Spotify (${state.spTracks.length})</span></button>` : ""}
              <button class="chip ${state.filter === "local" ? "active" : ""}" data-filter="local">Папка RuzTune (${state.localTracks.length})</button>
              <button class="chip ${state.filter === "liked" ? "active" : ""}" data-filter="liked">Мне нравится (${likedCount})</button>
            </div>
          `
          : ""
      }

      ${contentHtml}
    </section>
    ${renderRightNowPlayingPane(list)}
  `;
}

// ===== Collections Tab: Multi-Source Mix + Algorithms + Genres + Similar + Moods + Live Radio =====
function renderCollectionsView(animate = true) {
  const m = state.mixes;
  const heroCovers = m?.hero?.covers || [];
  const hasMixTracks = (m?.hero?.tracks?.length || 0) > 0;
  const connectedSources = getConnectedSources();
  const activeMixSources = (m?.activeSources && m.activeSources.length > 0) ? m.activeSources : connectedSources;
  const spinCls = state.mixesLoading ? "is-spinning" : "";
  const tuned = hasCustomMixPrefs();
  const sections = m?.sections || [
    { id: "mix_discover", title: "Открытия", subtitle: "В вашем вкусе", badge: "ОТКРЫТИЯ", gradient: "linear-gradient(160deg,#9333ea 0%,#c026d3 52%,#581c87 100%)", covers: [], tracks: [] },
    { id: "mix_new", title: "Новинки", subtitle: "Свежие треки вне вашей медиатеки", badge: "НОВИНКИ", gradient: "linear-gradient(160deg,#0891b2 0%,#06b6d4 52%,#164e63 100%)", covers: [], tracks: [] },
    { id: "mix_day_1", title: "Плейлист дня 1", subtitle: "По вашему вкусу", badge: "МИКС ДНЯ", gradient: "linear-gradient(160deg,#2563eb 0%,#3b82f6 52%,#1e3a8a 100%)", covers: [], tracks: [] },
    { id: "mix_day_2", title: "Плейлист дня 2", subtitle: "Персональная волна", badge: "МИКС ДНЯ", gradient: "linear-gradient(160deg,#db2777 0%,#ec4899 52%,#831843 100%)", covers: [], tracks: [] },
    { id: "mix_day_3", title: "Плейлист дня 3", subtitle: "Обновляется каждый день", badge: "МИКС ДНЯ", gradient: "linear-gradient(160deg,#ea580c 0%,#f97316 52%,#7c2d12 100%)", covers: [], tracks: [] },
  ];
  const similarTracks = (m?.similar || []).slice(0, 12);
  const likedTotal = getDeduplicatedLikedCount();
  const libTotal = getAllLibraryTracks().length;

  return `
    <section class="glass-panel ${animate ? "view-animate" : ""}" style="gap:24px">
      <!-- 1. Yandex-Music-Style Calm Wave Hero -->
      <div class="mix-hero ym-wave-hero">
        <div class="ym-wave-aura" aria-hidden="true"></div>
        <div class="mix-hero-content">
          ${
            activeMixSources.length > 0
              ? `<div class="ym-wave-sources">
                   ${activeMixSources.map((s) => renderProviderLogo(s, 18)).join("")}
                   <span>По вашим сервисам</span>
                 </div>`
              : ""
          }
          <h1 class="mix-hero-title">Моя волна</h1>
          <p class="mix-hero-desc">
            ${
              hasMixTracks
                ? escapeHtml(m.hero.subtitle)
                : connectedSources.length > 0
                ? "Персональный поток под ваш вкус — без повторов"
                : "Подключите музыкальные сервисы, чтобы собрать персональную волну и подборки"
            }
          </p>
          <div class="cta-group" style="margin-top:6px">
            ${
              hasMixTracks
                ? `
                  <button class="btn-lime ym-wave-play-btn" id="playHeroMixBtn">${SVG.play}<span>Слушать</span></button>
                  <button class="btn-glass" id="openMixTuneBtn">${SVG.sliders}<span>Настроить${tuned ? " •" : ""}</span></button>
                  <button class="btn-glass" id="openHeroMixListBtn">${SVG.music}<span>Треки (${m.hero.tracks.length})</span></button>
                  <button class="btn-glass ${spinCls}" id="refreshMixBtn" title="Обновить волну">${SVG.refresh}<span>Обновить</span></button>
                  <button class="btn-glass" id="saveHeroMixBtn" title="Сохранить как плейлист">${SVG.plus}<span>Сохранить</span></button>
                `
                : `
                  <button class="btn-lime" id="mixVkLoginBtn">${SVG.link}<span>Подключить сервисы</span></button>
                  <button class="btn-glass" id="openMixTuneBtn">${SVG.sliders}<span>Настроить</span></button>
                  ${connectedSources.length > 0 || state.localTracks.length > 0 ? `<button class="btn-glass ${spinCls}" id="refreshMixBtn">${SVG.refresh}<span>Собрать волну</span></button>` : ""}
                `
            }
          </div>
        </div>

        <div class="mix-mosaic">
          <div class="mix-tile" style="width:100px;height:100px;left:0;top:24px;background:var(--bg-elevated)">
            ${heroCovers[1] ? `<img src="${escapeHtml(heroCovers[1])}" alt="" />` : SVG.musicLg}
          </div>
          <div class="mix-tile" style="width:100px;height:100px;right:0;top:24px;background:var(--bg-elevated)">
            ${heroCovers[2] ? `<img src="${escapeHtml(heroCovers[2])}" alt="" />` : SVG.sparkles}
          </div>
          <div class="mix-tile" style="width:132px;height:132px;left:62px;top:6px;background:var(--bg-surface)">
            ${heroCovers[0] ? `<img src="${escapeHtml(heroCovers[0])}" alt="" />` : SVG.musicLg}
          </div>
        </div>
      </div>

      <!-- 1B. Yandex-Music-Style Quick Access Strip -->
      <div class="ym-quick-tiles">
        <button class="ym-quick-tile" id="quickTileLikedBtn" type="button">
          <span class="ym-quick-icon liked">${SVG.heartFill}</span>
          <span class="ym-quick-meta">
            <span class="ym-quick-title">Мне нравится</span>
            <span class="ym-quick-sub">${likedTotal > 0 ? `${likedTotal} трек(ов)` : "Избранные треки"}</span>
          </span>
          <span class="ym-quick-chev">${SVG.chevronRight}</span>
        </button>
        <button class="ym-quick-tile" id="quickTileCollectionBtn" type="button">
          <span class="ym-quick-icon">${SVG.music}</span>
          <span class="ym-quick-meta">
            <span class="ym-quick-title">Вся коллекция</span>
            <span class="ym-quick-sub">${libTotal > 0 ? `${libTotal} трек(ов)` : "Откройте вашу музыку"}</span>
          </span>
          <span class="ym-quick-chev">${SVG.chevronRight}</span>
        </button>
      </div>

      <!-- 2. "Собрано для вас" (Открытия, Новинки, Плейлист дня 1/2/3) -->
      <div style="display:flex;flex-direction:column;gap:12px">
        <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap">
          <div>
            <h2 style="font-size:20px;font-weight:800;letter-spacing:-0.02em">Собрано для вас</h2>
            <p style="font-size:12.5px;color:var(--text-secondary)">Открытия, новинки и плейлисты дня</p>
          </div>
          <button class="btn-glass ${spinCls}" id="refreshMixSmallBtn" style="padding:7px 14px;font-size:12px">${SVG.refresh}<span>Обновить</span></button>
        </div>

        <div class="algo-cards-row">
          ${sections
            .map((sec, idx) => {
              const pal = ALGO_CARD_PALETTES[idx % ALGO_CARD_PALETTES.length];
              return `
              <div class="algo-card" style="--c1:${pal.c1};--c2:${pal.c2}" data-open-mix="${sec.id}">
                <div class="algo-card-top">
                  <span class="algo-card-badge">${escapeHtml(sec.badge || "ПОДБОРКА")}</span>
                  <div class="algo-card-title">${escapeHtml(sec.title)}</div>
                  <div class="algo-card-sub">${escapeHtml(sec.subtitle)}</div>
                </div>
                <div class="algo-card-bottom">
                  <span class="algo-card-count">${sec.trackCount || (sec.tracks || []).length || 0} треков</span>
                  <button class="algo-card-play" data-play-mix="${sec.id}" title="Включить «${escapeHtml(sec.title)}»">${SVG.play}</button>
                </div>
              </div>
            `;
            })
            .join("")}
        </div>

        <button class="tune-recs-bar" id="openMixTuneBarBtn" type="button">
          ${tuned ? `<span class="tune-active-dot"></span>` : ""}
          <span>Настроить рекомендации</span>
          ${SVG.chevronRight}
        </button>
      </div>

      <!-- 3. "Жанры" -->
      <div style="display:flex;flex-direction:column;gap:12px">
        <div>
          <h2 style="font-size:20px;font-weight:800;letter-spacing:-0.02em">Жанры</h2>
          <p style="font-size:12.5px;color:var(--text-secondary)">Подборки по направлениям</p>
        </div>
        <div class="genre-grid">
          ${GENRE_CARDS.map(
            (g) => `
            <button class="genre-tile" style="--c1:${g.c1};--c2:${g.c2}" data-discover-genre="${g.id}" type="button">
              ${SVG.play}
              <span>${escapeHtml(g.title)}</span>
            </button>
          `
          ).join("")}
        </div>
      </div>

      <!-- 4. "Похоже на прослушанное" -->
      ${
        similarTracks.length > 0
          ? `
            <div style="display:flex;flex-direction:column;gap:12px">
              <div>
                <h2 style="font-size:20px;font-weight:800;letter-spacing:-0.02em">Похоже на прослушанное</h2>
                <p style="font-size:12.5px;color:var(--text-secondary)">Свежие треки, близкие к вашей коллекции</p>
              </div>
              <div class="similar-grid">
                ${similarTracks
                  .map((t) => {
                    const isCur = !state.currentItem?.isRadio && state.currentItem?.id === t.id;
                    const inLib = Boolean(findInProviderLibrary(t));
                    return `
                      <div class="similar-row ${isCur ? "is-playing" : ""}" data-play-similar="${escapeHtml(t.id)}">
                        <div class="tr-art" style="width:46px;height:46px;border-radius:11px">${t.cover ? renderCoverImg(t.cover) : SVG.music}</div>
                        <div class="tr-meta" style="flex:1">
                          <span class="tr-title" style="${isCur ? "color:var(--accent)" : ""}">${escapeHtml(t.title)}${getSourceBadgeHtml(t.source)}</span>
                          <span class="tr-artist">${escapeHtml(t.artist)}</span>
                        </div>
                        <button class="row-act-btn ${inLib ? "liked" : ""}" data-add-pl-track="${escapeHtml(t.id)}" title="Добавить в медиатеку или плейлист">${inLib ? SVG.checkCurrent : SVG.plus}</button>
                      </div>
                    `;
                  })
                  .join("")}
              </div>
            </div>
          `
          : ""
      }

      <!-- 5. "Настроения и занятия" -->
      <div style="display:flex;flex-direction:column;gap:12px">
        <div>
          <h2 style="font-size:20px;font-weight:800;letter-spacing:-0.02em">Настроения и занятия</h2>
          <p style="font-size:12.5px;color:var(--text-secondary)">Музыка под любой момент</p>
        </div>
        <div class="mood-cards-row">
          ${MOOD_ACTIVITY_CARDS.map(
            (mc) => `
            <div class="mood-card" style="--c1:${mc.c1};--c2:${mc.c2}" data-discover-mood="${mc.id}">
              <div class="mood-card-title">${escapeHtml(mc.title)}</div>
              <div class="mood-card-sub">${escapeHtml(mc.sub)}</div>
            </div>
          `
          ).join("")}
        </div>
      </div>

      <!-- 5B. Yandex My Wave (when Yandex Music is connected) -->
      ${
        state.ymUser
          ? `
            <div style="display:flex;flex-direction:column;gap:12px">
              <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap">
                <div>
                  <h2 style="font-size:20px;font-weight:800;letter-spacing:-0.02em">Моя волна · Яндекс Музыка</h2>
                  <p style="font-size:12px;color:var(--text-secondary)">Персональный бесконечный поток из вашего Яндекс аккаунта</p>
                </div>
                <div class="cta-group">
                  ${state.ymWave.length > 0 ? `<button class="btn-lime" id="playYmWaveBtn" style="padding:7px 14px;font-size:12px">${SVG.play}<span>Слушать волну</span></button>` : ""}
                  <button class="btn-glass ${state.ymWaveLoading ? "is-spinning" : ""}" id="refreshYmWaveBtn" style="padding:7px 14px;font-size:12px">${SVG.refresh}<span>Обновить</span></button>
                </div>
              </div>
              ${
                state.ymWave.length > 0
                  ? `<div class="similar-grid">
                      ${state.ymWave.slice(0, 6).map((t) => {
                        const isCur = !state.currentItem?.isRadio && state.currentItem?.id === t.id;
                        const inLib = Boolean(findInProviderLibrary(t));
                        return `
                          <div class="similar-row ${isCur ? "is-playing" : ""}" data-play-ymwave="${escapeHtml(t.id)}">
                            <div class="tr-art" style="width:46px;height:46px;border-radius:11px">${t.cover ? renderCoverImg(t.cover) : SVG.music}</div>
                            <div class="tr-meta" style="flex:1">
                              <span class="tr-title" style="${isCur ? "color:var(--accent)" : ""}">${escapeHtml(t.title)}${getSourceBadgeHtml("yandex")}</span>
                              <span class="tr-artist">${escapeHtml(t.artist)}</span>
                            </div>
                            <button class="row-act-btn ${inLib ? "liked" : ""}" data-add-pl-track="${escapeHtml(t.id)}" title="Добавить в Яндекс Музыку или плейлист">${inLib ? SVG.checkCurrent : SVG.plus}</button>
                          </div>
                        `;
                      }).join("")}
                    </div>`
                  : `<div style="font-size:12.5px;color:var(--text-muted)">Нажмите «Обновить», чтобы загрузить треки Моей волны.</div>`
              }
            </div>
          `
          : ""
      }

      <!-- 5C. SoundCloud Trends (always available, even without sign-in!) -->
      ${
        state.scCharts.length > 0
          ? `
            <div style="display:flex;flex-direction:column;gap:12px">
              <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap">
                <div>
                  <h2 style="font-size:20px;font-weight:800;letter-spacing:-0.02em">Тренды SoundCloud</h2>
                  <p style="font-size:12px;color:var(--text-secondary)">Популярные треки SoundCloud прямо сейчас</p>
                </div>
                <button class="btn-glass" id="playScChartsBtn" style="padding:7px 14px;font-size:12px">${SVG.play}<span>Слушать чарт</span></button>
              </div>
              <div class="similar-grid">
                ${state.scCharts.slice(0, 6).map((t) => {
                  const isCur = !state.currentItem?.isRadio && state.currentItem?.id === t.id;
                  const inLib = Boolean(findInProviderLibrary(t));
                  return `
                    <div class="similar-row ${isCur ? "is-playing" : ""}" data-play-scchart="${escapeHtml(t.id)}">
                      <div class="tr-art" style="width:46px;height:46px;border-radius:11px">${t.cover ? renderCoverImg(t.cover) : SVG.music}</div>
                      <div class="tr-meta" style="flex:1">
                        <span class="tr-title" style="${isCur ? "color:var(--accent)" : ""}">${escapeHtml(t.title)}${getSourceBadgeHtml("soundcloud")}</span>
                        <span class="tr-artist">${escapeHtml(t.artist)}</span>
                      </div>
                      <button class="row-act-btn ${inLib ? "liked" : ""}" data-add-pl-track="${escapeHtml(t.id)}" title="Добавить в SoundCloud или плейлист">${inLib ? SVG.checkCurrent : SVG.plus}</button>
                    </div>
                  `;
                }).join("")}
              </div>
            </div>
          `
          : ""
      }

      <!-- 6. Live Online Radio Section -->
      <div style="display:flex;flex-direction:column;gap:14px;margin-top:4px">
        <div style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:10px">
          <div>
            <h2 style="font-size:20px;font-weight:800;letter-spacing:-0.02em">Онлайн-радио</h2>
            <p style="font-size:12px;color:var(--text-secondary)">Прямой эфир и поиск радиостанций по названию</p>
          </div>
        </div>

        <div class="search-hero-bar">
          <span style="color:var(--accent);display:inline-flex">${SVG.search}</span>
          <input class="ios-search-input" id="radioSearchInput" type="search" placeholder="Найти радиостанцию по названию (Record, Europa, Jazz, Lofi, Rock)..." value="${escapeHtml(state.radioQuery)}" />
          <span id="radioLoadingIndicator">${state.radioLoading ? renderEqWaves(true) : ""}</span>
          <button class="search-clear-btn ${state.radioQuery ? "" : "hidden"}" id="clearRadioSearchBtn" type="button" aria-label="Очистить поиск радио">${SVG.close}</button>
        </div>

        <div class="chips">
          ${RADIO_TAGS.map((t) => `<button class="chip ${state.radioTag === t.id ? "active" : ""}" data-radio-tag="${t.id}">${t.label}</button>`).join("")}
        </div>

        <div class="radio-grid" id="radioResultsContainer">
          ${renderRadioGridHtml()}
        </div>
      </div>
    </section>
    ${renderRightNowPlayingPane(getDisplayedTracks())}
  `;
}

// ===== Dedicated Music Search & Download View (Smooth In-Place Results + Themed Clear) =====
function renderSearchView(animate = true) {
  const combined = getCombinedSearchTracks();
  const srcDefs = [
    { id: "vk", label: "VK Музыка" },
    { id: "yandex", label: "Яндекс" },
    { id: "youtube", label: "YouTube Music" },
    { id: "soundcloud", label: "SoundCloud" },
    { id: "spotify", label: "Spotify" },
  ];
  return `
    <section class="glass-panel ${animate ? "view-animate" : ""}">
      <div class="panel-header">
        <div>
          <h1 class="ios-large-title">Поиск</h1>
          <p class="ios-subtitle">Треки из вашей коллекции и подключённых музыкальных сервисов</p>
        </div>
      </div>

      <div class="search-hero-bar">
        <span style="color:var(--accent);display:inline-flex">${SVG.search}</span>
        <input class="ios-search-input" id="musicSearchInput" type="search" autocomplete="off" spellcheck="false" placeholder="Введите название песни или исполнителя..." value="${escapeHtml(state.searchQuery)}" />
        <span id="searchLoadingIndicator">${state.vkSearching ? renderEqWaves(true) : ""}</span>
        <button class="search-clear-btn ${state.searchQuery ? "" : "hidden"}" id="clearMusicSearchBtn" type="button" aria-label="Очистить поиск">${SVG.close}</button>
      </div>

      <div class="search-source-chips">
        ${srcDefs
          .map(
            (sd) => `<button class="src-chip ${state.searchSources.includes(sd.id) ? "active" : ""}" type="button" data-toggle-search-src="${sd.id}">${renderProviderLogo(sd.id, 16)}<span>${sd.label}</span></button>`
          )
          .join("")}
      </div>

      <div id="searchResultsContainer">
        ${renderSearchResultsHtml()}
      </div>
    </section>
    ${renderRightNowPlayingPane(combined)}
  `;
}

function renderPlaylistsView(animate = true) {
  const allPls = getAllPlaylists();
  return `
    <section class="glass-panel ${animate ? "view-animate" : ""}">
      <div class="panel-header">
        <div>
          <h1 class="ios-large-title">Плейлисты</h1>
          <p class="ios-subtitle">${allPls.length ? `Всего плейлистов: ${allPls.length}` : "Создавайте свои плейлисты или подключите музыкальные сервисы"}</p>
        </div>
        <div class="cta-group">
          <button class="btn-lime" id="createPlMainBtn">${SVG.plus}<span>Создать плейлист</span></button>
          <button class="btn-glass" id="plVkBtn">${SVG.link}<span>Источники</span></button>
        </div>
      </div>

      ${
        allPls.length === 0
          ? `<div class="empty-state"><div class="empty-icon-wrap">${SVG.folder}</div><div class="empty-title">Плейлистов пока нет</div><p class="empty-desc">Создайте свой плейлист или подключите VK, Яндекс Музыку, YouTube Music, SoundCloud или Spotify.</p><button class="btn-lime" id="emptyCreatePlBtn">${SVG.plus}<span>Создать плейлист</span></button></div>`
          : `
              <div class="playlist-grid">
              ${allPls
                .map((pl) => {
                  const isShared = pl.source === "shared";
                  const isRemote = pl.source === "vk" || pl.source === "yandex" || pl.source === "youtube" || pl.source === "soundcloud" || pl.source === "spotify";
                  const cnt = isRemote
                    ? (pl.count ?? 0)
                    : isShared
                    ? (state.sharedFolderTracks[pl.id]?.length ?? pl.trackCount ?? 0)
                    : (pl.trackIds || []).length;
                  const sub = isShared
                    ? `${cnt} трек(ов) • ${Math.max(1, (pl.members || []).length)} участн.`
                    : `${cnt} трек(ов)`;
                  const badgeCls = isShared ? "shared" : isRemote ? "logo-pill" : "";
                  const badgeHtml = isRemote
                    ? `${renderProviderLogo(pl.source, 16)}`
                    : isShared
                    ? "Общая"
                    : "RuzTune";
                  return `
                    <div class="pl-card" data-open-pl="${pl.id}">
                      <div class="pl-cover">
                        <span class="pl-badge ${badgeCls}" title="${escapeHtml(getSourceLabel(pl.source))}">${badgeHtml}</span>
                        ${!isRemote ? `<button class="pl-del-btn" data-del-pl="${pl.id}" title="Удалить плейлист">${SVG.trash}</button>` : ""}
                        ${pl.cover ? renderCoverImg(pl.cover) : isShared ? SVG.users : SVG.musicLg}
                      </div>
                      <div style="font-size:14px;font-weight:700;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${escapeHtml(pl.title)}</div>
                      <div style="font-size:12px;color:var(--text-secondary)">${sub}</div>
                    </div>
                  `;
                })
                .join("")}
            </div>
          `
      }
    </section>
    ${renderRightNowPlayingPane(state.activeQueue.length > 0 ? state.activeQueue : getAllLibraryTracks())}
  `;
}

function renderSettingsView(animate = true) {
  const s = state.settings;
  const eq = s.eq || DEFAULT_SETTINGS.eq;
  const eqBands = Array.isArray(eq.bands) && eq.bands.length === 5 ? eq.bands : [0, 0, 0, 0, 0];
  const sleepLeft = state.sleepTimerEndAt > Date.now() ? Math.ceil((state.sleepTimerEndAt - Date.now()) / 60000) : 0;
  const hkDefs = [
    { key: "playPause", label: "Воспроизведение / Пауза" },
    { key: "nextTrack", label: "Следующий трек" },
    { key: "prevTrack", label: "Предыдущий трек" },
    { key: "toggleHud", label: "Показать / скрыть HUD (поверх окон)" },
    { key: "fullscreen", label: "Полноэкранный режим" },
  ];
  const isMac = isMacPlatform();
  const hudToggleLabel = formatHotkeyLabel(s.hotkeys.toggleHud || getDefaultHotkeys().toggleHud);
  const fullScreenLabel = formatHotkeyLabel(s.hotkeys.fullscreen || getDefaultHotkeys().fullscreen);

  return `
    <section class="glass-panel ${animate ? "view-animate" : ""}">
      <div class="panel-header">
        <div>
          <h1 class="ios-large-title">Настройки</h1>
          <p class="ios-subtitle">Оформление, звук, сервисы и клавиши</p>
        </div>
        <button class="btn-glass" id="resetSettingsBtn" style="padding:9px 16px;font-size:12.5px">Сбросить по умолчанию</button>
      </div>

      <div class="settings-grid-clean">
        <div class="settings-col">
          <div class="cc-tile">
            <div>
              <div class="cc-title">Оформление</div>
              <div class="cc-sub">Тема, акцентный цвет, размытие и плотность списка</div>
            </div>
            <div class="ios-segmented">
              <button class="seg-btn ${s.theme === "dark" ? "active" : ""}" data-set-theme="dark">Тёмная</button>
              <button class="seg-btn ${s.theme === "amoled" ? "active" : ""}" data-set-theme="amoled">AMOLED</button>
              <button class="seg-btn ${s.theme === "light" ? "active" : ""}" data-set-theme="light">Светлая</button>
            </div>

            <div style="display:flex;flex-direction:column;gap:9px">
              <div style="font-size:12px;font-weight:600">Акцентный цвет</div>
              <div class="swatch-row">
                ${PRESET_SWATCHES.map(
                  (hex) => `<button class="swatch-btn ${!s.dynamicAccent && s.accent.toUpperCase() === hex ? "active" : ""}" style="background:${hex}" data-preset-hex="${hex}">${!s.dynamicAccent && s.accent.toUpperCase() === hex ? SVG.check : ""}</button>`
                ).join("")}

                <button class="hex-trigger-pill ${state.colorWheelOpen ? "open" : ""}" id="hexTriggerBtn" type="button" title="Открыть круговую палитру">
                  <span class="hex-trigger-dot"></span>
                  <span id="hexTriggerText">${escapeHtml(getEffectiveAccent().toUpperCase())}</span>
                </button>

                <div class="wheel-popover ${state.colorWheelOpen ? "open" : ""}" id="wheelPopover">
                  <div class="wheel-stage" id="wheelStage">
                    <canvas class="wheel-canvas" id="wheelCanvas"></canvas>
                    <div class="wheel-tooltip" id="wheelTooltip">Lime</div>
                    <div class="wheel-cursor" id="wheelCursor"></div>
                  </div>
                  <div class="brightness-track" id="brightnessTrack"><div class="brightness-thumb" id="brightnessThumb"></div></div>
                  <div class="wheel-footer">
                    <input class="wheel-hex-input" id="wheelHexInput" value="${escapeHtml(s.accent.toUpperCase())}" maxlength="7" />
                    <button class="btn-glass wheel-done-btn" id="closeWheelBtn" type="button">Готово</button>
                  </div>
                </div>
              </div>

              <div class="dynamic-accent-row ${s.dynamicAccent ? "active" : ""}" id="dynamicAccentRow">
                <div style="display:flex;align-items:center;gap:10px;min-width:0">
                  <span id="dynamicAccentDot" style="width:14px;height:14px;border-radius:999px;background:${escapeHtml(getEffectiveAccent())};box-shadow:0 0 10px var(--accent-glow);flex-shrink:0"></span>
                  <div style="display:flex;flex-direction:column;gap:1px">
                    <span style="font-size:12.5px;font-weight:600">Цвет из обложки трека</span>
                    <span style="font-size:11px;color:var(--text-muted)">Автоматически подстраивает акцент под текущую песню <span id="dynamicAccentHex">${s.dynamicAccent && state.dynamicCoverColor ? `(${state.dynamicCoverColor})` : ""}</span></span>
                  </div>
                </div>
                <button class="ios-check-btn ${s.dynamicAccent ? "checked" : ""}" id="toggleDynamicAccentBtn" type="button" role="checkbox" aria-checked="${s.dynamicAccent ? "true" : "false"}" aria-label="Цвет из обложки трека">${s.dynamicAccent ? SVG.check : ""}</button>
              </div>

              <div class="dynamic-accent-row accent-logos-row ${s.accentLogos ? "active" : ""}" id="accentLogosRow">
                <div style="display:flex;align-items:center;gap:10px;min-width:0">
                  <span class="accent-logos-preview-pair" aria-hidden="true">${renderProviderLogo("vk", 16)}${renderProviderLogo("yandex", 16)}${renderProviderLogo("youtube", 16)}</span>
                  <div style="display:flex;flex-direction:column;gap:1px">
                    <span style="font-size:12.5px;font-weight:600">Логотипы сервисов в акцентном цвете</span>
                    <span style="font-size:11px;color:var(--text-muted)">Перекрашивает иконки всех музыкальных сервисов в цвет акцента</span>
                  </div>
                </div>
                <button class="ios-check-btn ${s.accentLogos ? "checked" : ""}" id="toggleAccentLogosBtn" type="button" role="checkbox" aria-checked="${s.accentLogos ? "true" : "false"}" aria-label="Логотипы сервисов в акцентном цвете">${s.accentLogos ? SVG.check : ""}</button>
              </div>
            </div>

            <div style="display:flex;flex-direction:column;gap:6px">
              <div class="ios-toggle-row">
                <span style="font-size:12.5px">Размытие стекла (Blur)</span>
                <span style="font-size:12.5px;font-weight:700;color:var(--accent)" id="blurValLabel">${s.blur}px</span>
              </div>
              <input class="ios-range" type="range" min="0" max="44" value="${s.blur}" id="blurRange" />
            </div>

            <div style="display:flex;flex-direction:column;gap:6px">
              <span style="font-size:12px;font-weight:600">Плотность списка треков</span>
              <div class="ios-segmented">
                <button class="seg-btn ${s.density === "compact" ? "active" : ""}" data-set-density="compact">Компактный</button>
                <button class="seg-btn ${s.density === "normal" ? "active" : ""}" data-set-density="normal">Обычный</button>
              </div>
            </div>
          </div>

          <div class="cc-tile">
            <div>
              <div class="cc-title">Источники музыки и синхронизация</div>
              <div class="cc-sub">Подключайте нужные сервисы — единая медиатека, поиск и общие папки</div>
            </div>
            <div class="settings-providers-list">
              ${[
                { id: "vk", short: "VK", name: "VK Музыка", user: state.vkUser ? getVkDisplayName(state.vkUser) : "", tracks: state.vkTracks.length },
                { id: "yandex", short: "ЯМ", name: "Яндекс Музыка", user: state.ymUser?.name || "", tracks: state.ymTracks.length },
                { id: "youtube", short: "YT", name: "YouTube Music", user: state.ytUser?.name || "", tracks: state.ytTracks.length },
                { id: "soundcloud", short: "SC", name: "SoundCloud", user: state.scUser?.name || "", tracks: state.scTracks.length },
                { id: "spotify", short: "SP", name: "Spotify", user: state.spUser ? `${state.spUser.name} (${state.spUser.isPremium ? "Premium" : "Free"})` : "", tracks: state.spTracks.length },
              ]
                .map(
                  (p) => `
                  <div class="settings-prov-row">
                    <div style="display:flex;align-items:center;gap:10px;min-width:0">
                      <span class="provider-icon-wrap" style="width:34px;height:34px">${renderProviderLogo(p.id, 34, "prov-logo-card")}</span>
                      <div style="min-width:0">
                        <div style="font-size:13px;font-weight:700">${p.name}</div>
                        <div style="font-size:11px;color:${p.user ? "var(--accent)" : "var(--text-muted)"};white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${
                          p.user ? `${escapeHtml(p.user)} • ${p.tracks} трек.` : "Не подключён"
                        }</div>
                      </div>
                    </div>
                    ${
                      p.user
                        ? `<button class="btn-danger-soft" data-settings-prov-logout="${p.id}" style="padding:6px 11px;font-size:11.5px;min-height:30px">Выйти</button>`
                        : `<button class="btn-glass" data-settings-prov-connect="${p.id}" style="padding:6px 11px;font-size:11.5px;min-height:30px">Войти</button>`
                    }
                  </div>
                `
                )
                .join("")}
            </div>
            <div class="ios-toggle-row" style="margin-top:2px">
              <div style="display:flex;flex-direction:column;gap:1px">
                <span style="font-size:12.5px;font-weight:600">Синхронизация лайков</span>
                <span style="font-size:11px;color:var(--text-muted)">Дублировать добавление треков в другие подключённые сервисы</span>
              </div>
              <button class="ios-switch ${s.syncLikes ? "on" : ""}" id="toggleSyncLikesBtn" type="button"><span class="ios-switch-knob"></span></button>
            </div>
            <button class="btn-glass" id="settingsVkConnectBtn" style="width:100%;border-radius:13px;padding:9px;font-size:12.5px">${SVG.link}<span>Открыть центр источников</span></button>
            <div style="display:flex;flex-direction:column;gap:5px">
              <span style="font-size:11.5px;font-weight:600">Папка музыки (${state.localTracks.length} файл.)</span>
              <div class="path-chip">${escapeHtml(state.musicDir || "data/music")}</div>
              <span style="font-size:11.5px;font-weight:600;margin-top:4px">Папка скачанных треков</span>
              <div class="path-chip">${escapeHtml(state.downloadsDir || "data/downloads")}</div>
            </div>
          </div>
        </div>

        <div class="settings-col">
          <!-- Real 5-Band Web Audio Equalizer & Playback Settings (All Platforms!) -->
          <div class="cc-tile">
            <div style="display:flex;align-items:center;justify-content:space-between;gap:12px">
              <div>
                <div class="cc-title">Эквалайзер и звук</div>
                <div class="cc-sub">5-полосный эквалайзер, скорость и таймер сна</div>
              </div>
              <button class="ios-switch ${eq.enabled ? "on" : ""}" id="toggleEqBtn" type="button" aria-label="Включить эквалайзер"><span class="ios-switch-knob"></span></button>
            </div>

            <div class="eq-presets-row">
              ${EQ_PRESETS.map(
                (p) => `<button class="eq-preset-btn ${eq.preset === p.id ? "active" : ""}" data-eq-preset="${p.id}" type="button">${p.label}</button>`
              ).join("")}
            </div>

            <div class="eq-bands-grid ${eq.enabled ? "" : "disabled"}">
              ${EQ_BANDS.map((b, i) => {
                const val = Number(eqBands[i]) || 0;
                return `
                  <div class="eq-band-col">
                    <span class="eq-band-db" id="eqDb_${i}">${val > 0 ? `+${val}` : val} дБ</span>
                    <div class="eq-slider-wrap">
                      <input class="eq-band-slider" type="range" min="-12" max="12" step="1" value="${val}" data-eq-band="${i}" />
                    </div>
                    <span class="eq-band-freq">${b.label}</span>
                    <span class="eq-band-label">${b.sub}</span>
                  </div>
                `;
              }).join("")}
            </div>

            <div style="display:flex;flex-direction:column;gap:6px">
              <span style="font-size:12px;font-weight:600">Скорость воспроизведения</span>
              <div class="ios-segmented">
                ${[0.75, 1, 1.25, 1.5]
                  .map((r) => `<button class="seg-btn ${Number(s.playbackRate || 1) === r ? "active" : ""}" data-set-rate="${r}">${r}×</button>`)
                  .join("")}
              </div>
            </div>

            <div style="display:flex;flex-direction:column;gap:6px">
              <div class="ios-toggle-row">
                <span style="font-size:12px;font-weight:600">Таймер сна</span>
                <span style="font-size:11.5px;font-weight:700;color:var(--accent)" id="sleepTimerRemainLabel">${sleepLeft > 0 ? `Осталось ${sleepLeft} мин` : "Выкл"}</span>
              </div>
              <div class="ios-segmented">
                ${[0, 15, 30, 45, 60]
                  .map((m) => `<button class="seg-btn ${(sleepLeft > 0 ? state.sleepTimerMinutes : 0) === m ? "active" : ""}" data-set-sleep="${m}">${m === 0 ? "Выкл" : `${m}м`}</button>`)
                  .join("")}
              </div>
            </div>

            <div class="ios-toggle-row">
              <span>Плавное затухание звука</span>
              <button class="ios-switch ${s.smoothFade !== false ? "on" : ""}" id="toggleSmoothFadeBtn" type="button"><span class="ios-switch-knob"></span></button>
            </div>
          </div>

          <div class="cc-tile">
            <div>
              <div class="cc-title">Скрытые из рекомендаций</div>
              <div class="cc-sub">Треки, исполнители и похожие подборки, отмеченные кнопкой «Не нравится»</div>
            </div>
            ${(() => {
              const d = state.dislikes || { tracks: [], artists: [], similar: [] };
              const dTracks = Array.isArray(d.tracks) ? d.tracks : [];
              const dArtists = Array.isArray(d.artists) ? d.artists : [];
              const dSimilar = Array.isArray(d.similar) ? d.similar : [];
              const totalHidden = dTracks.length + dArtists.length + dSimilar.length;
              if (totalHidden === 0) {
                return `<div style="font-size:12px;color:var(--text-muted)">Список пуст — нажмите или удерживайте кнопку дизлайка в плеере, чтобы настроить рекомендации.</div>`;
              }
              const pills = [
                ...dArtists.map((it) => ({ mode: "artist", key: it.key, tag: "Автор", label: it.name || it.key })),
                ...dSimilar.map((it) => ({ mode: "similar", key: it.key, tag: "Похожие", label: it.label || it.key })),
                ...dTracks.map((it) => ({ mode: "track", key: it.key || it.id, tag: "Трек", label: it.artist && it.title ? `${it.artist} — ${it.title}` : it.title || it.key })),
              ];
              return `
                <div class="disliked-chips-list">
                  ${pills
                    .slice(0, 30)
                    .map(
                      (p) => `
                        <span class="disliked-chip">
                          <span class="disliked-chip-tag">${p.tag}</span>
                          <span class="disliked-chip-lbl">${escapeHtml(p.label)}</span>
                          <button class="disliked-chip-del" type="button" data-remove-dislike="${p.mode}" data-dislike-key="${escapeHtml(p.key)}" title="Вернуть в рекомендации">${SVG.close}</button>
                        </span>
                      `
                    )
                    .join("")}
                </div>
              `;
            })()}
          </div>

          <div class="cc-tile desktop-only">
            <div>
              <div class="cc-title">Мини-плеер поверх всех окон (HUD)</div>
              <div class="cc-sub">${
                isMac
                  ? `Открывайте и скрывайте поверх окон сочетанием ${escapeHtml(hudToggleLabel)} или по кнопке ✕`
                  : `Зажмите H + J на 1 секунду или используйте ${escapeHtml(hudToggleLabel)}, чтобы открыть или скрыть поверх окон`
              }</div>
            </div>
            <div class="ios-toggle-row">
              <span>Показать HUD сейчас</span>
              <button class="ios-switch ${s.overlayEnabled ? "on" : ""}" data-toggle-setting="overlayEnabled"><span class="ios-switch-knob"></span></button>
            </div>
            <div style="display:flex;align-items:center;gap:18px">
              <div style="display:flex;flex-direction:column;gap:6px">
                <span style="font-size:11.5px;color:var(--text-secondary)">Позиция на экране</span>
                <div class="pos-grid-9">
                  ${Array.from({ length: 9 }).map((_, i) => `<button class="pos-dot ${s.overlayPos === i ? "active" : ""}" data-set-pos="${i}"></button>`).join("")}
                </div>
              </div>
              <div style="flex:1;display:flex;flex-direction:column;gap:10px">
                <span style="font-size:11.5px;color:var(--text-secondary)">Стиль карточки</span>
                <div class="ios-segmented">
                  <button class="seg-btn ${s.overlaySize === "compact" ? "active" : ""}" data-set-osize="compact">Капсула</button>
                  <button class="seg-btn ${s.overlaySize === "expanded" ? "active" : ""}" data-set-osize="expanded">Карточка</button>
                </div>
                <div class="ios-toggle-row">
                  <span style="font-size:12px">Прозрачность HUD</span>
                  <span style="font-size:12px;font-weight:700;color:var(--accent)" id="hudOpLabel">${s.overlayOpacity}%</span>
                </div>
                <input class="ios-range" type="range" min="20" max="100" value="${s.overlayOpacity}" id="hudOpacityRange" />
              </div>
            </div>
          </div>

          <div class="cc-tile desktop-only">
            <div style="display:flex;align-items:flex-start;justify-content:space-between;gap:12px">
              <div>
                <div class="cc-title">Горячие клавиши${isMac ? " (macOS)" : ""}</div>
                <div class="cc-sub">${
                  isMac
                    ? `Нажмите на строку для переназначения (поддерживаются ⌘, ⌥, ⌃, ⇧). Полный экран — ${escapeHtml(fullScreenLabel)}`
                    : `Нажмите на строку для переназначения. HUD — удержание H + J (1 сек), полный экран — ${escapeHtml(fullScreenLabel)}`
                }</div>
              </div>
              <button class="btn-glass" id="resetHotkeysBtn" type="button" style="padding:6px 11px;font-size:11.5px;min-height:30px;flex-shrink:0">Сбросить</button>
            </div>
            <div style="display:flex;flex-direction:column;gap:8px">
              ${hkDefs
                .map(({ key, label }) => {
                  const isRec = state.recordingHotkey === key;
                  const val = s.hotkeys[key] || getDefaultHotkeys()[key];
                  return `<div class="hotkey-row ${isRec ? "recording" : ""}" data-record-hk="${key}"><span>${label}</span><span class="hotkey-kbd">${isRec ? "Нажмите клавишу..." : escapeHtml(formatHotkeyLabel(val))}</span></div>`;
                })
                .join("")}
            </div>
          </div>
        </div>
      </div>
    </section>
    ${renderRightNowPlayingPane(state.activeQueue.length > 0 ? state.activeQueue : getAllLibraryTracks())}
  `;
}

function renderPlayerDock() {
  const cur = state.currentItem;
  const isRadio = Boolean(cur?.isRadio);
  const pct = !isRadio && state.duration > 0 ? (state.currentTime / state.duration) * 100 : 0;
  const isLiked = cur && !isRadio && isTrackLiked(cur);
  const isVkTrack = Boolean(cur && !isRadio && isStreamProviderTrack(cur));
  const isInMyVk = Boolean(isVkTrack && findInProviderLibrary(cur));

  return `
    <footer class="player-island" id="playerIslandDock" data-dock-mode="${!cur ? "empty" : isRadio ? "radio" : isVkTrack ? "vk" : "local"}" data-dock-cover="${escapeHtml(cur?.cover || "")}">
      <div class="pi-inner">
        <div class="pi-left">
          <div class="pi-art" id="dockArtBox" style="${isRadio && cur.accent ? `background:${cur.accent}` : ""}">
            ${cur && cur.cover ? renderCoverImg(cur.cover) : isRadio ? SVG.radio : SVG.music}
          </div>
          <div class="tr-meta" style="flex:1">
            <span class="tr-title" id="dockTitle" data-marquee-text="${escapeHtml(cur ? cur.title : "RuzTune")}">${cur ? escapeHtml(cur.title) : "RuzTune"}</span>
            <span class="tr-artist ${cur && !isRadio ? "artist-link" : ""}" id="dockArtist">${cur ? escapeHtml(cur.artist) : "Выберите трек или радио"}</span>
          </div>
          ${
            cur && !isRadio
              ? `
                <div class="pi-left-actions">
                  <button class="row-act-btn ${isLiked ? "liked" : ""}" data-like-track="${cur.id}" title="${isLiked ? "Убрать из избранного" : "В избранное"}">${isLiked ? SVG.heartFill : SVG.heart}</button>
                  <button class="row-act-btn dislike-btn" id="dockDislikeBtn" type="button" title="Не нравится (удерживайте или ПКМ для выбора)">${SVG.dislike}</button>
                  ${
                    isVkTrack
                      ? `<button class="dock-vk-btn ${isInMyVk ? "in-vk" : ""}" id="dockVkToggleBtn" title="${isInMyVk ? `Убрать из ${getSourceLabel(cur.source)}` : `Добавить в ${getSourceLabel(cur.source)}`}">${isInMyVk ? SVG.checkCurrent : SVG.plus}</button>`
                      : `<button class="row-act-btn" data-add-pl-track="${cur.id}" title="Добавить в плейлист">${SVG.plus}</button>
                         <button class="row-act-btn danger" data-del-track="${cur.id}" title="Удалить трек с ПК">${SVG.trash}</button>`
                  }
                </div>
              `
              : ""
          }
        </div>

        <div class="pi-mobile-controls">
          ${
            cur && !isRadio
              ? isVkTrack
                ? `<button class="pi-mob-btn ${isInMyVk ? "in-vk" : ""}" id="mobVkToggleBtn" aria-label="${isInMyVk ? `Убрать из ${getSourceLabel(cur.source)}` : `Добавить в ${getSourceLabel(cur.source)}`}">${isInMyVk ? SVG.checkCurrent : SVG.plus}</button>`
                : `<button class="pi-mob-btn" data-add-pl-track="${cur.id}" aria-label="Добавить в плейлист">${SVG.plus}</button>`
              : ""
          }
          <button class="pi-mob-play" id="mobPlayPauseBtn" aria-label="Пауза / Старт">${state.isPlaying ? SVG.pause : SVG.play}</button>
          <button class="pi-mob-btn" id="mobNextBtn" aria-label="Следующий трек">${SVG.next}</button>
        </div>

        <div class="pi-center">
          <div class="pi-controls">
            <button class="pi-icon-btn ${state.settings.shuffle ? "active" : ""}" id="btnShuffle" title="Перемешать">${SVG.shuffle}</button>
            <button class="pi-icon-btn primary" id="btnPrev" title="Предыдущий">${SVG.prev}</button>
            <button class="pi-play-btn" id="btnPlayPause" title="Пауза / Старт">${state.isPlaying ? SVG.pause : SVG.play}</button>
            <button class="pi-icon-btn primary" id="btnNext" title="Следующий">${SVG.next}</button>
            <button class="pi-icon-btn ${state.settings.repeat !== "off" ? "active" : ""}" id="btnRepeat" title="Повтор">${SVG.repeat}</button>
          </div>

          <div class="pi-scrubber">
            ${
              isRadio
                ? `<span style="font-size:11px;font-weight:700;color:var(--accent);display:inline-flex;align-items:center;gap:6px"><span class="live-dot"></span>ПРЯМОЙ ЭФИР • ${escapeHtml(cur.title)}</span>`
                : `
                  <span class="time-txt" id="timeCurrent">${formatTime(state.currentTime)}</span>
                  <input class="seek-slider" id="seekSlider" type="range" min="0" max="100" step="0.1" value="${pct}" style="background:linear-gradient(90deg, var(--accent) ${pct}%, var(--bg-hover) ${pct}%)" />
                  <span class="time-txt" id="timeDuration">${formatTime(state.duration)}</span>
                `
            }
          </div>
        </div>

        <div class="pi-right">
          ${cur && !isRadio ? `<button class="pi-icon-btn ${state.lyricsModalOpen || (state.desktopDrawerOpen && state.desktopNpTab === "lyrics") ? "active" : ""}" id="btnDockLyrics" title="Текст песни">${SVG.lyrics}</button>` : ""}
          <button class="pi-icon-btn ${state.desktopDrawerOpen && state.desktopNpTab === "queue" ? "active" : ""}" id="btnDockQueue" title="Очередь воспроизведения">${SVG.queue}</button>
          <button class="pi-icon-btn" id="btnMute" title="Звук">${state.muted || state.settings.volume === 0 ? SVG.volumeMute : SVG.volume}</button>
          <input class="vol-slider" id="volSlider" type="range" min="0" max="1" step="0.01" value="${state.muted ? 0 : state.settings.volume}" />
        </div>
      </div>
      <div class="pi-mini-progress-track">
        <div class="pi-mini-progress-fill" id="miniProgressFill" style="width:${isRadio ? 100 : pct}%"></div>
      </div>
    </footer>
  `;
}

// ===== Mobile Full-Screen Now Playing Sheet (Swipe Cover Left/Right to Change Track) =====
let mfpSkipLock = false;

function getFullPlayerContext() {
  const cur = state.currentItem;
  if (cur?.isRadio) return { eyebrow: "ПРЯМОЙ ЭФИР", title: "Онлайн-радио" };
  if (state.activeMixView) return { eyebrow: state.activeMixView.badge || "МИКС ДНЯ • RUZTUNE", title: state.activeMixView.title || "Микс дня" };
  if (state.activePlaylistId) {
    const pl = getAllPlaylists().find((p) => p.id === state.activePlaylistId);
    if (pl) {
      const srcLbl =
        pl.source === "shared"
          ? "ОБЩАЯ ПАПКА"
          : PROVIDER_LOGOS[pl.source]
          ? `ПЛЕЙЛИСТ • ${getSourceLabel(pl.source).toUpperCase()}`
          : "ПЛЕЙЛИСТ RUZTUNE";
      return { eyebrow: srcLbl, title: pl.title };
    }
  }
  return {
    eyebrow: cur?.source ? getSourceLabel(cur.source).toUpperCase() : "СЕЙЧАС ИГРАЕТ",
    title: state.filter === "liked" ? "Избранное" : "Моя музыка",
  };
}

function getNeighborItems() {
  const cur = state.currentItem;
  if (cur?.isRadio) {
    const list = state.radioStations || [];
    if (list.length <= 1) return { prevItem: null, nextItem: null, queueList: list };
    const idx = list.findIndex((s) => s.id === cur.id);
    const prevSt = list[(idx - 1 + list.length) % list.length];
    const nextSt = list[(idx + 1) % list.length];
    const toItem = (st) => ({ id: st.id, title: st.name, artist: st.tags || "Онлайн-радио", cover: st.favicon || null, accent: st.accent, isRadio: true });
    return { prevItem: toItem(prevSt), nextItem: toItem(nextSt), queueList: list };
  }
  const list = state.activeQueue.length > 0 ? state.activeQueue : getDisplayedTracks();
  if (list.length <= 1) return { prevItem: null, nextItem: null, queueList: list };
  const idx = list.findIndex((t) => t.id === cur?.id);
  const safeIdx = idx < 0 ? 0 : idx;
  const prevItem =
    state.playHistory.length > 0
      ? state.playHistory[state.playHistory.length - 1]?.track
      : list[(safeIdx - 1 + list.length) % list.length];
  const nextItem = peekNextTrack(list) || list[(safeIdx + 1) % list.length];
  return {
    prevItem,
    nextItem,
    queueList: list,
  };
}

function renderMfpCoverCardHtml(item, fallbackLabel = "RuzTune") {
  if (!item) {
    return `<div class="mfp-cover-card"><div class="mfp-cover-placeholder">${SVG.musicLg}<span style="font-size:13px;font-weight:600">${escapeHtml(fallbackLabel)}</span></div></div>`;
  }
  const bgStyle = item.isRadio && item.accent ? `style="background:${item.accent}"` : "";
  return `
    <div class="mfp-cover-card" ${bgStyle}>
      ${
        item.cover
          ? `<img src="${escapeHtml(item.cover)}" alt="" draggable="false" />`
          : `<div class="mfp-cover-placeholder">${item.isRadio ? SVG.radio : SVG.musicLg}<span style="font-size:13px;font-weight:600;text-align:center;padding:0 16px">${escapeHtml(item.title || fallbackLabel)}</span></div>`
      }
    </div>
  `;
}

function openMobileFullPlayer() {
  if (!mobileLayout()) return;
  const el = document.getElementById("mobileFullPlayer");
  if (!el) return;
  state.fullPlayerOpen = true;
  state.fullPlayerQueueOpen = false;
  renderMobileFullPlayer();
  el.setAttribute("aria-hidden", "false");
  el.style.transform = "";
  requestAnimationFrame(() => el.classList.add("open"));
}

function closeMobileFullPlayer() {
  closeDislikeMenu();
  const el = document.getElementById("mobileFullPlayer");
  state.fullPlayerOpen = false;
  state.fullPlayerQueueOpen = false;
  state.fullPlayerSeeking = false;
  if (!el) return;
  el.classList.remove("dragging-sheet");
  el.style.transform = "";
  el.classList.remove("open");
  el.setAttribute("aria-hidden", "true");
}

function animateFullPlayerSkip(direction) {
  if (mfpSkipLock) return;
  const trackEl = document.getElementById("mfpCoverTrack");
  const stageEl = document.getElementById("mfpCoverStage");
  const curSlide = document.getElementById("mfpSlideCur");
  const targetSlide = direction < 0 ? document.getElementById("mfpSlideNext") : document.getElementById("mfpSlidePrev");
  if (!trackEl || !stageEl) {
    if (direction < 0) playNext(false);
    else playPrev(true);
    return;
  }
  const slideDist = (curSlide?.offsetWidth || (stageEl.clientWidth * 0.84) || 320) * 1.08;
  mfpSkipLock = true;
  // Start switching audio IMMEDIATELY at 0ms while the cover slides (zero dead wait!)
  if (direction < 0) playNext(false, { deferFullPlayerRender: true });
  else playPrev(true, { deferFullPlayerRender: true });

  trackEl.classList.remove("swiping");
  trackEl.style.transition = "transform 0.21s cubic-bezier(0.22, 1, 0.36, 1)";
  trackEl.style.transform = `translate3d(${direction * slideDist}px, 0, 0)`;
  if (curSlide) {
    curSlide.style.transition = "transform 0.21s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.19s ease";
    curSlide.style.transform = "translate3d(0, 0, 0) scale(0.88)";
    curSlide.style.opacity = "0.4";
  }
  if (targetSlide) {
    targetSlide.style.transition = "transform 0.21s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.19s ease";
    targetSlide.style.transform = `translate3d(${direction < 0 ? "108%" : "-108%"}, 0, 0) scale(1)`;
    targetSlide.style.opacity = "1";
  }
  setTimeout(() => {
    mfpSkipLock = false;
    if (state.fullPlayerOpen) renderMobileFullPlayer();
  }, 215);
}

function renderMobileFullPlayer() {
  const el = document.getElementById("mobileFullPlayer");
  if (!el) return;
  if (!state.fullPlayerOpen) {
    el.classList.remove("open");
    el.setAttribute("aria-hidden", "true");
    return;
  }

  const cur = state.currentItem;
  const isRadio = Boolean(cur?.isRadio);
  const pct = !isRadio && state.duration > 0 ? (state.currentTime / state.duration) * 100 : 0;
  const remainSec = !isRadio && state.duration > 0 ? Math.max(0, state.duration - state.currentTime) : 0;
  const isLiked = Boolean(cur && !isRadio && isTrackLiked(cur));
  const isVkTrack = Boolean(cur && !isRadio && isStreamProviderTrack(cur));
  const isInMyVk = Boolean(isVkTrack && findInProviderLibrary(cur));
  const ctx = getFullPlayerContext();
  const { prevItem, nextItem, queueList } = getNeighborItems();
  const hasMultiple = Boolean(prevItem || nextItem);
  const bgCover = cur?.cover ? `background-image:url('${escapeHtml(cur.cover.replace(/'/g, "\\'"))}')` : "";
  const repeatLabel = state.settings.repeat === "one" ? "Повтор 1" : state.settings.repeat === "all" ? "Повтор все" : "Повтор";

  el.setAttribute("data-mfp-item-id", cur?.id || "");
  el.setAttribute("data-mfp-radio", isRadio ? "1" : "0");
  el.innerHTML = `
    <div class="mfp-bg-art" style="${bgCover}"></div>
    <div class="mfp-bg-scrim"></div>

    <div class="mfp-content">
      <div>
        <div class="mfp-grabber-wrap" id="mfpGrabberArea">
          <div class="mfp-grabber"></div>
        </div>
        <div class="mfp-header" id="mfpHeaderArea">
          <button class="mfp-hdr-btn" id="mfpCloseBtn" aria-label="Свернуть плеер">${SVG.chevronDownLg}</button>
          <div class="mfp-hdr-center">
            <span class="mfp-hdr-eyebrow">${escapeHtml(ctx.eyebrow)}</span>
            <span class="mfp-hdr-context">${escapeHtml(ctx.title)}</span>
          </div>
          <button class="mfp-hdr-btn" id="mfpQueueTopBtn" aria-label="Очередь">${SVG.queue}</button>
        </div>
      </div>

      <div class="mfp-cover-stage ${state.fullPlayerHasSwiped || !hasMultiple ? "has-swiped" : ""}" id="mfpCoverStage">
        <div class="mfp-cover-track" id="mfpCoverTrack">
          ${prevItem ? `<div class="mfp-cover-slide prev" id="mfpSlidePrev">${renderMfpCoverCardHtml(prevItem)}</div>` : ""}
          <div class="mfp-cover-slide current ${state.isPlaying ? "" : "paused"}" id="mfpSlideCur">${renderMfpCoverCardHtml(cur, "Выберите трек")}</div>
          ${nextItem ? `<div class="mfp-cover-slide next" id="mfpSlideNext">${renderMfpCoverCardHtml(nextItem)}</div>` : ""}
        </div>
        ${hasMultiple ? `<div class="mfp-swipe-hint">← Свайп по обложке для смены трека →</div>` : ""}
      </div>

      <div style="display:flex;flex-direction:column;gap:14px">
        <div class="mfp-info-row">
          <div class="mfp-track-meta">
            <div class="mfp-title" id="mfpTitle" data-marquee-text="${escapeHtml(cur ? cur.title : "Ничего не играет")}">${cur ? escapeHtml(cur.title) : "Ничего не играет"}</div>
            <div class="mfp-artist ${cur && !isRadio ? "artist-link" : ""}" id="mfpArtistBtn">${cur ? escapeHtml(cur.artist) : "Нажмите Play, чтобы начать"}</div>
          </div>
          ${
            cur && !isRadio
              ? `
                <div class="mfp-quick-btns">
                  <button class="mfp-circle-btn ${isInMyVk ? "active" : ""}" id="mfpPrimaryAddBtn" aria-label="${isVkTrack ? (isInMyVk ? `Убрать из ${getSourceLabel(cur.source)}` : `Добавить в ${getSourceLabel(cur.source)}`) : "В плейлист"}">
                    ${isVkTrack ? (isInMyVk ? SVG.checkCurrent : SVG.plus) : SVG.plus}
                  </button>
                  <button class="mfp-circle-btn ${isLiked ? "active" : ""}" id="mfpLikeBtn" aria-label="${isLiked ? "Убрать из избранного" : "В избранное"}">
                    ${isLiked ? SVG.heartFill : SVG.heart}
                  </button>
                </div>
              `
              : ""
          }
        </div>

        ${
          !isRadio
            ? `
              <div class="mfp-pills-row">
                <button class="mfp-pill-btn ${state.settings.shuffle ? "active" : ""}" id="mfpShuffleBtn">${SVG.shuffle}<span>Перемешать</span></button>
                <button class="mfp-pill-btn ${state.settings.repeat !== "off" ? "active" : ""}" id="mfpRepeatBtn">${SVG.repeat}<span>${repeatLabel}</span></button>
                ${cur ? `<button class="mfp-pill-btn" id="mfpDownloadBtn">${SVG.download}<span>Скачать</span></button>` : ""}
                ${cur ? `<button class="mfp-pill-btn mfp-dislike-pill" id="mfpDislikeBtn" type="button" title="Не нравится (удерживайте для вариантов)" aria-label="Не нравится">${SVG.dislike}</button>` : ""}
                ${cur ? `<button class="mfp-pill-btn" id="mfpAddPlBtn">${SVG.folder}<span>В плейлист</span></button>` : ""}
              </div>
            `
            : ""
        }

        <div class="mfp-scrubber-wrap">
          ${
            isRadio
              ? `<div style="display:flex;align-items:center;justify-content:center;gap:8px;padding:8px 0;font-size:12.5px;font-weight:700;color:var(--accent)"><span class="live-dot"></span><span>ПРЯМОЙ ЭФИР</span>${renderEqWaves(state.isPlaying)}</div>`
              : `
                <input class="mfp-seek-slider" id="mfpSeekSlider" type="range" min="0" max="100" step="0.1" value="${pct}" style="background:linear-gradient(90deg, var(--accent) ${pct}%, var(--border-strong) ${pct}%)" />
                <div class="mfp-time-row">
                  <span id="mfpTimeCurrent">${formatTime(state.currentTime)}</span>
                  <span id="mfpTimeRemain">${state.duration > 0 ? `-${formatTime(remainSec)}` : "0:00"}</span>
                </div>
              `
          }
        </div>

        <div class="mfp-transport">
          <button class="mfp-skip-btn" id="mfpPrevBtn" aria-label="Предыдущий трек">${SVG.prev}</button>
          <button class="mfp-play-btn" id="mfpPlayBtn" aria-label="Пауза / Старт">${state.isPlaying ? SVG.pause : SVG.play}</button>
          <button class="mfp-skip-btn" id="mfpNextBtn" aria-label="Следующий трек">${SVG.next}</button>
        </div>
      </div>

      ${
        isRadio
          ? `
            <div class="mfp-bottom-dock" id="mfpQueueDockBtn">
              <div class="mfp-dock-title">
                ${SVG.queue}
                <span>Станции (${queueList.length})</span>
              </div>
            </div>
          `
          : `
            <div class="mfp-bottom-dock dual">
              <div class="mfp-bottom-tabs">
                <button class="mfp-bottom-tab-btn" id="mfpQueueDockBtn" type="button">
                  <span>Очередь</span>
                  ${queueList.length ? `<span class="mfp-count-pill">${formatCompactCount(queueList.length)}</span>` : ""}
                </button>
                <button class="mfp-bottom-tab-btn" id="mfpLyricsDockBtn" type="button">
                  <span>Текст</span>
                </button>
              </div>
            </div>
          `
      }
    </div>

    <div class="mfp-queue-sheet with-tabs ${state.fullPlayerQueueOpen ? "open" : ""}" id="mfpQueueSheet">
      <div class="mfp-sheet-mini-bar">
        <div class="mfp-sheet-mini-art" ${isRadio && cur?.accent ? `style="background:${cur.accent}"` : ""}>
          ${cur?.cover ? renderCoverImg(cur.cover) : isRadio ? SVG.radio : SVG.music}
        </div>
        <div class="mfp-sheet-mini-meta">
          <div class="mfp-sheet-mini-title" id="mfpSheetTitle" data-marquee-text="${escapeHtml(cur ? cur.title : "RuzTune")}">${cur ? escapeHtml(cur.title) : "RuzTune"}</div>
          <div class="mfp-sheet-mini-artist ${cur && !isRadio ? "artist-link" : ""}" id="mfpSheetArtistBtn">${cur ? escapeHtml(cur.artist) : ""}</div>
        </div>
        <div class="mfp-sheet-mini-ctrls">
          ${
            cur && !isRadio
              ? `<button class="mfp-sheet-icon-btn ${isInMyVk ? "active" : ""}" id="mfpSheetAddBtn" aria-label="Добавить">${isVkTrack ? (isInMyVk ? SVG.checkCurrent : SVG.plus) : SVG.plus}</button>`
              : ""
          }
          <button class="mfp-sheet-icon-btn" id="mfpSheetPlayBtn" aria-label="Пауза / Старт">${state.isPlaying ? SVG.pause : SVG.play}</button>
          <button class="mfp-sheet-icon-btn" id="mfpSheetNextBtn" aria-label="Следующий">${SVG.next}</button>
        </div>
      </div>

      <div class="mfp-sheet-body-card">
        <div class="mfp-sheet-grabber-hit" id="mfpCloseQueueBtn" title="Свернуть">
          <div class="mfp-grabber"></div>
        </div>

        ${
          isRadio
            ? `<div style="display:flex;align-items:center;justify-content:space-between;padding-bottom:10px"><h3 style="font-size:16px;font-weight:800">Радиостанции</h3></div>`
            : `
              <div class="mfp-sheet-tabs">
                <button class="mfp-sheet-tab ${state.fullPlayerSheetTab !== "lyrics" ? "active" : ""}" type="button" data-mfp-sheet-tab="queue">
                  <span>Очередь</span>
                  ${queueList.length ? `<span class="mfp-count-pill">${formatCompactCount(queueList.length)}</span>` : ""}
                </button>
                <button class="mfp-sheet-tab ${state.fullPlayerSheetTab === "lyrics" ? "active" : ""}" type="button" data-mfp-sheet-tab="lyrics">
                  <span>Текст</span>
                </button>
              </div>
            `
        }

        <div class="mfp-sheet-content">
          ${
            !isRadio && state.fullPlayerSheetTab === "lyrics"
              ? `<div class="lyrics-scroll" id="mfpLyricsScroll">${renderLyricsInnerHtml(false)}</div>`
              : `
                <div class="mfp-queue-list" style="padding-top:10px">
                  ${
                    queueList.length === 0
                      ? `<div style="padding:28px 12px;text-align:center;color:var(--text-secondary);font-size:13.5px">Очередь пока пуста</div>`
                      : queueList
                          .slice(0, 80)
                          .map((item) => {
                            const active = cur && item.id === cur.id;
                            const title = isRadio ? item.name : item.title;
                            const artist = isRadio ? item.tags || "Онлайн-радио" : item.artist;
                            const cover = isRadio ? item.favicon : item.cover;
                            return `
                              <div class="mfp-queue-item ${active ? "active" : ""}" data-mfp-pick="${escapeHtml(item.id)}">
                                <div class="mfp-queue-art" ${isRadio && item.accent ? `style="background:${item.accent}"` : ""}>
                                  ${cover ? `<img src="${escapeHtml(cover)}" alt="" loading="lazy" />` : isRadio ? SVG.radio : SVG.music}
                                </div>
                                <div class="tr-meta" style="flex:1">
                                  <span class="tr-title" style="${active ? "color:var(--accent)" : ""}">${escapeHtml(title)}</span>
                                  <span class="tr-artist">${escapeHtml(artist)}</span>
                                </div>
                                ${active ? renderEqWaves(state.isPlaying) : !isRadio && item.duration ? `<span class="time-txt" style="text-align:right">${formatTime(item.duration)}</span>` : ""}
                              </div>
                            `;
                          })
                          .join("")
                  }
                </div>
              `
          }
        </div>

        ${
          !isRadio
            ? `
              <div class="mfp-sheet-scrubber">
                <input class="mfp-seek-slider" id="mfpSheetSeekSlider" type="range" min="0" max="100" step="0.1" value="${pct}" style="background:linear-gradient(90deg, var(--accent) ${pct}%, var(--border-strong) ${pct}%)" />
                <div class="mfp-time-row">
                  <span id="mfpSheetTimeCurrent">${formatTime(state.currentTime)}</span>
                  <span id="mfpSheetTimeRemain">${state.duration > 0 ? `-${formatTime(remainSec)}` : "0:00"}</span>
                </div>
              </div>
            `
            : ""
        }
      </div>
    </div>
  `;

  bindMobileFullPlayerEvents(el, hasMultiple, isRadio);
  syncOverflowMarquees(el);
  if (state.fullPlayerQueueOpen && state.fullPlayerSheetTab === "lyrics") {
    ensureLyricsForCurrentTrack(false);
    requestAnimationFrame(() => syncLyricsPlayback(true));
  }
}

function bindMobileFullPlayerEvents(sheetEl, hasMultiple, isRadio) {
  sheetEl.querySelector("#mfpCloseBtn")?.addEventListener("click", closeMobileFullPlayer);
  sheetEl.querySelector("#mfpPlayBtn")?.addEventListener("click", togglePlayPause);
  sheetEl.querySelector("#mfpPrevBtn")?.addEventListener("click", () => {
    if (!isRadio && state.playHistory.length === 0 && getCurrentPlaybackTime() > 3) {
      seekToPosition(0);
      return;
    }
    animateFullPlayerSkip(1);
  });
  sheetEl.querySelector("#mfpNextBtn")?.addEventListener("click", () => animateFullPlayerSkip(-1));

  sheetEl.querySelector("#mfpPrimaryAddBtn")?.addEventListener("click", () => {
    const cur = state.currentItem;
    if (!cur || cur.isRadio) return;
    if (isStreamProviderTrack(cur)) toggleTrackInProvider(cur);
    else {
      state.addToPlTrackId = cur.id;
      renderAddToPlaylistModal();
    }
  });
  sheetEl.querySelector("#mfpLikeBtn")?.addEventListener("click", () => {
    if (state.currentItem && !state.currentItem.isRadio) toggleFavorite(state.currentItem);
  });
  sheetEl.querySelector("#mfpShuffleBtn")?.addEventListener("click", () => {
    state.settings.shuffle = !state.settings.shuffle;
    upcomingShuffleTrackId = null;
    persistSettings(true);
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
    prefetchUpcomingTracks(true);
  });
  sheetEl.querySelector("#mfpRepeatBtn")?.addEventListener("click", () => {
    const order = ["off", "all", "one"];
    state.settings.repeat = order[(order.indexOf(state.settings.repeat) + 1) % order.length];
    persistSettings(true);
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
    showToast(state.settings.repeat === "off" ? "Повтор выключен" : state.settings.repeat === "all" ? "Повтор списка" : "Повтор одного трека");
  });
  sheetEl.querySelector("#mfpDownloadBtn")?.addEventListener("click", () => {
    if (state.currentItem && !state.currentItem.isRadio) downloadTrackToPC(state.currentItem);
  });
  attachDislikeInteractions(sheetEl.querySelector("#mfpDislikeBtn"), () => state.currentItem);
  sheetEl.querySelector("#mfpAddPlBtn")?.addEventListener("click", () => {
    if (state.currentItem && !state.currentItem.isRadio) {
      state.addToPlTrackId = state.currentItem.id;
      renderAddToPlaylistModal();
    }
  });

  const openSheetTab = (tabName) => {
    state.fullPlayerSheetTab = isRadio ? "queue" : tabName;
    state.fullPlayerQueueOpen = true;
    renderMobileFullPlayer();
    if (state.fullPlayerSheetTab === "lyrics") ensureLyricsForCurrentTrack(false);
  };
  sheetEl.querySelector("#mfpQueueTopBtn")?.addEventListener("click", () => openSheetTab("queue"));
  sheetEl.querySelector("#mfpQueueDockBtn")?.addEventListener("click", () => openSheetTab("queue"));
  sheetEl.querySelector("#mfpLyricsDockBtn")?.addEventListener("click", () => openSheetTab("lyrics"));
  sheetEl.querySelectorAll("[data-mfp-sheet-tab]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const t = btn.getAttribute("data-mfp-sheet-tab");
      if (state.fullPlayerSheetTab === t) return;
      state.fullPlayerSheetTab = t;
      renderMobileFullPlayer();
      if (t === "lyrics") ensureLyricsForCurrentTrack(false);
    });
  });
  sheetEl.querySelector("#mfpCloseQueueBtn")?.addEventListener("click", () => {
    state.fullPlayerQueueOpen = false;
    sheetEl.querySelector("#mfpQueueSheet")?.classList.remove("open");
  });
  sheetEl.querySelector("#mfpSheetPlayBtn")?.addEventListener("click", togglePlayPause);
  sheetEl.querySelector("#mfpSheetNextBtn")?.addEventListener("click", () => playNext(false));
  sheetEl.querySelector("#mfpSheetAddBtn")?.addEventListener("click", () => {
    const cur = state.currentItem;
    if (!cur || cur.isRadio) return;
    if (isStreamProviderTrack(cur)) toggleTrackInProvider(cur);
    else {
      state.addToPlTrackId = cur.id;
      renderAddToPlaylistModal();
    }
  });
  for (const sel of ["#mfpArtistBtn", "#mfpSheetArtistBtn"]) {
    sheetEl.querySelector(sel)?.addEventListener("click", (e) => {
      e.stopPropagation();
      const cur = state.currentItem;
      if (cur && !cur.isRadio && cur.artist) handleArtistClick(cur.artist, cur.source || "");
    });
  }
  bindLyricsScrollContainer(sheetEl.querySelector("#mfpLyricsScroll"));

  // Sheet bottom seek scrubber (for Queue & Lyrics sheet!)
  const sheetSeek = sheetEl.querySelector("#mfpSheetSeekSlider");
  if (sheetSeek) {
    const updateShPreview = () => {
      const pct = Number(sheetSeek.value);
      sheetSeek.style.background = `linear-gradient(90deg, var(--accent) ${pct}%, var(--border-strong) ${pct}%)`;
      if (state.duration > 0) {
        const target = (pct / 100) * state.duration;
        const cEl = sheetEl.querySelector("#mfpSheetTimeCurrent");
        const rEl = sheetEl.querySelector("#mfpSheetTimeRemain");
        if (cEl) cEl.textContent = formatTime(target);
        if (rEl) rEl.textContent = `-${formatTime(Math.max(0, state.duration - target))}`;
      }
    };
    sheetSeek.addEventListener("pointerdown", () => { state.fullPlayerSeeking = true; });
    sheetSeek.addEventListener("input", () => {
      state.fullPlayerSeeking = true;
      updateShPreview();
    });
    const commitShSeek = () => {
      if (state.duration > 0) {
        seekToPosition((Number(sheetSeek.value) / 100) * state.duration);
        state.lyricsUserScrollUntil = 0;
        syncLyricsPlayback(true);
      }
      state.fullPlayerSeeking = false;
    };
    sheetSeek.addEventListener("change", commitShSeek);
    sheetSeek.addEventListener("pointerup", commitShSeek);
    sheetSeek.addEventListener("pointercancel", () => { state.fullPlayerSeeking = false; });
  }
  sheetEl.querySelectorAll("[data-mfp-pick]").forEach((row) => {
    row.addEventListener("click", () => {
      const id = row.getAttribute("data-mfp-pick");
      state.fullPlayerQueueOpen = false;
      if (isRadio) {
        const st = state.radioStations.find((s) => s.id === id);
        if (st) playRadioStation(st);
      } else {
        const list = state.activeQueue.length > 0 ? state.activeQueue : getDisplayedTracks();
        const tr = list.find((t) => t.id === id) || getAllTracksMap().get(id);
        if (tr) playTrack(tr, list, Boolean(state.activeMixView));
      }
      renderMobileFullPlayer();
    });
  });

  // Smooth touch-friendly progress scrubber
  const mfpSeek = sheetEl.querySelector("#mfpSeekSlider");
  if (mfpSeek) {
    const updatePreview = () => {
      const pct = Number(mfpSeek.value);
      mfpSeek.style.background = `linear-gradient(90deg, var(--accent) ${pct}%, var(--border-strong) ${pct}%)`;
      if (state.duration > 0) {
        const target = (pct / 100) * state.duration;
        const cEl = sheetEl.querySelector("#mfpTimeCurrent");
        const rEl = sheetEl.querySelector("#mfpTimeRemain");
        if (cEl) cEl.textContent = formatTime(target);
        if (rEl) rEl.textContent = `-${formatTime(Math.max(0, state.duration - target))}`;
      }
    };
    mfpSeek.addEventListener("pointerdown", () => { state.fullPlayerSeeking = true; });
    mfpSeek.addEventListener("input", () => {
      state.fullPlayerSeeking = true;
      updatePreview();
    });
    const commitSeek = () => {
      if (state.duration > 0) {
        seekToPosition((Number(mfpSeek.value) / 100) * state.duration);
      }
      state.fullPlayerSeeking = false;
    };
    mfpSeek.addEventListener("change", commitSeek);
    mfpSeek.addEventListener("pointerup", commitSeek);
    mfpSeek.addEventListener("pointercancel", () => { state.fullPlayerSeeking = false; });
  }

  // Interactive horizontal cover swipe (left = next track, right = prev track) + vertical drag-to-dismiss
  const stage = sheetEl.querySelector("#mfpCoverStage");
  const track = sheetEl.querySelector("#mfpCoverTrack");
  const curSlide = sheetEl.querySelector("#mfpSlideCur");
  const prevSlide = sheetEl.querySelector("#mfpSlidePrev");
  const nextSlide = sheetEl.querySelector("#mfpSlideNext");

  if (stage && track) {
    let gesture = null;
    const resetCoverTransforms = (animate = true) => {
      if (animate) {
        track.classList.remove("swiping");
        track.style.transition = "transform 0.34s cubic-bezier(0.22, 1, 0.36, 1)";
      }
      track.style.transform = "translate3d(0, 0, 0)";
      if (curSlide) { curSlide.style.transform = ""; curSlide.style.opacity = ""; }
      if (prevSlide) { prevSlide.style.transform = ""; prevSlide.style.opacity = ""; }
      if (nextSlide) { nextSlide.style.transform = ""; nextSlide.style.opacity = ""; }
    };

    stage.addEventListener("pointerdown", (e) => {
      if (mfpSkipLock || e.button !== 0) return;
      gesture = {
        id: e.pointerId,
        x0: e.clientX,
        y0: e.clientY,
        dx: 0,
        dy: 0,
        t0: performance.now(),
        lastX: e.clientX,
        lastY: e.clientY,
        lastT: performance.now(),
        vx: 0,
        vy: 0,
        axis: null,
      };
      stage.setPointerCapture(e.pointerId);
    });

    stage.addEventListener("pointermove", (e) => {
      if (!gesture || e.pointerId !== gesture.id) return;
      const dx = e.clientX - gesture.x0;
      const dy = e.clientY - gesture.y0;
      const now = performance.now();
      const dt = Math.max(8, now - gesture.lastT);
      gesture.vx = (e.clientX - gesture.lastX) / dt;
      gesture.vy = (e.clientY - gesture.lastY) / dt;
      gesture.lastX = e.clientX;
      gesture.lastY = e.clientY;
      gesture.lastT = now;
      gesture.dx = dx;
      gesture.dy = dy;

      if (!gesture.axis && Math.hypot(dx, dy) > 8) {
        gesture.axis = Math.abs(dx) >= Math.abs(dy) ? "x" : "y";
        if (gesture.axis === "x") {
          track.classList.add("swiping");
          track.style.transition = "";
        } else if (dy > 0) {
          sheetEl.classList.add("dragging-sheet");
        }
      }

      if (gesture.axis === "x") {
        const w = stage.clientWidth || window.innerWidth || 360;
        const resist = hasMultiple ? 1 : 0.28;
        const moveX = dx * resist;
        const prog = Math.min(1, Math.abs(moveX) / (w * 0.85));
        track.style.transform = `translate3d(${moveX}px, 0, 0)`;
        if (curSlide) {
          const baseScale = state.isPlaying ? 1 : 0.91;
          const sc = baseScale - prog * 0.08;
          const rot = (moveX / w) * 5;
          curSlide.style.transform = `translate3d(0, 0, 0) scale(${sc.toFixed(3)}) rotate(${rot.toFixed(2)}deg)`;
          curSlide.style.opacity = String((1 - prog * 0.28).toFixed(3));
        }
        if (moveX < 0 && nextSlide) {
          nextSlide.style.transform = `translate3d(108%, 0, 0) scale(${(0.86 + prog * 0.14).toFixed(3)})`;
          nextSlide.style.opacity = String((0.45 + prog * 0.55).toFixed(3));
        }
        if (moveX > 0 && prevSlide) {
          prevSlide.style.transform = `translate3d(-108%, 0, 0) scale(${(0.86 + prog * 0.14).toFixed(3)})`;
          prevSlide.style.opacity = String((0.45 + prog * 0.55).toFixed(3));
        }
      } else if (gesture.axis === "y" && dy > 0) {
        sheetEl.style.transform = `translate3d(0, ${dy}px, 0)`;
      }
    });

    const finishGesture = (e, cancelled = false) => {
      if (!gesture || e.pointerId !== gesture.id) return;
      const g = gesture;
      gesture = null;

      if (g.axis === "x") {
        const w = stage.clientWidth || window.innerWidth || 360;
        const threshold = Math.min(78, w * 0.21);
        const fastFlick = Math.abs(g.vx) > 0.36 && Math.abs(g.dx) > 22;
        if (!cancelled && hasMultiple && (Math.abs(g.dx) > threshold || fastFlick)) {
          state.fullPlayerHasSwiped = true;
          const dir = g.dx < 0 ? -1 : 1; // -1 = swipe left (next), +1 = swipe right (prev)
          const slideDist = (curSlide?.offsetWidth || w * 0.84) * 1.08;
          const incomingSlide = dir < 0 ? nextSlide : prevSlide;
          mfpSkipLock = true;
          // Start loading next/prev track immediately while the cover slides!
          if (dir < 0) playNext(false, { deferFullPlayerRender: true });
          else playPrev(true, { deferFullPlayerRender: true });

          track.classList.remove("swiping");
          track.style.transition = "transform 0.21s cubic-bezier(0.22, 1, 0.36, 1)";
          track.style.transform = `translate3d(${dir * slideDist}px, 0, 0)`;
          if (curSlide) {
            curSlide.style.transition = "transform 0.21s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.19s ease";
            curSlide.style.transform = "translate3d(0, 0, 0) scale(0.86)";
            curSlide.style.opacity = "0.35";
          }
          if (incomingSlide) {
            incomingSlide.style.transition = "transform 0.21s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.19s ease";
            incomingSlide.style.transform = `translate3d(${dir < 0 ? "108%" : "-108%"}, 0, 0) scale(1)`;
            incomingSlide.style.opacity = "1";
          }
          setTimeout(() => {
            mfpSkipLock = false;
            if (state.fullPlayerOpen) renderMobileFullPlayer();
          }, 215);
        } else {
          resetCoverTransforms(true);
        }
      } else if (g.axis === "y") {
        sheetEl.classList.remove("dragging-sheet");
        sheetEl.style.borderRadius = "";
        if (!cancelled && (g.dy > 100 || (g.vy > 0.45 && g.dy > 36))) {
          closeMobileFullPlayer();
        } else {
          sheetEl.style.transform = "";
        }
      }
    };

    stage.addEventListener("pointerup", (e) => finishGesture(e, false));
    stage.addEventListener("pointercancel", (e) => finishGesture(e, true));
  }

  // Smooth, cancelable swipe-down-to-dismiss from ANY non-interactive area (top bar, header, margins, middle of card)
  const contentArea = sheetEl.querySelector(".mfp-content");
  if (contentArea) {
    let sheetDrag = null;
    contentArea.addEventListener("pointerdown", (e) => {
      if (state.fullPlayerQueueOpen || state.fullPlayerSeeking || mfpSkipLock || e.button !== 0) return;
      if (e.target.closest("button, input, #mfpCoverStage, .mfp-pills-row, .mfp-bottom-dock, [data-open-artist], .artist-link")) return;
      sheetDrag = {
        id: e.pointerId,
        x0: e.clientX,
        y0: e.clientY,
        dy: 0,
        lastY: e.clientY,
        lastT: performance.now(),
        vy: 0,
        locked: false,
      };
    });
    contentArea.addEventListener("pointermove", (e) => {
      if (!sheetDrag || e.pointerId !== sheetDrag.id) return;
      const dx = e.clientX - sheetDrag.x0;
      const dyRaw = e.clientY - sheetDrag.y0;
      if (!sheetDrag.locked) {
        if (Math.hypot(dx, dyRaw) < 8) return;
        if (dyRaw <= 0 || Math.abs(dx) > dyRaw * 0.9) {
          sheetDrag = null;
          return;
        }
        sheetDrag.locked = true;
        sheetEl.classList.add("dragging-sheet");
        try { contentArea.setPointerCapture(e.pointerId); } catch {}
      }
      const dy = Math.max(0, dyRaw);
      const now = performance.now();
      sheetDrag.vy = (e.clientY - sheetDrag.lastY) / Math.max(8, now - sheetDrag.lastT);
      sheetDrag.lastY = e.clientY;
      sheetDrag.lastT = now;
      sheetDrag.dy = dy;
      sheetEl.style.transform = `translate3d(0, ${dy}px, 0)`;
      sheetEl.style.borderRadius = `${Math.min(28, dy * 0.16).toFixed(1)}px`;
    });
    const endSheetDrag = (e, cancelled = false) => {
      if (!sheetDrag || e.pointerId !== sheetDrag.id) return;
      const g = sheetDrag;
      sheetDrag = null;
      if (!g.locked) return;
      sheetEl.classList.remove("dragging-sheet");
      sheetEl.style.borderRadius = "";
      if (!cancelled && (g.dy > 100 || (g.vy > 0.45 && g.dy > 36))) {
        closeMobileFullPlayer();
      } else {
        sheetEl.style.transform = "";
      }
    };
    contentArea.addEventListener("pointerup", (e) => endSheetDrag(e, false));
    contentArea.addEventListener("pointercancel", (e) => endSheetDrag(e, true));
  }
}

// Web fallback HUD (when running in browser without native desktop window)
function renderWebFloatingHud() {
  const hud = document.getElementById("floatingHud");
  if (state.isDesktop || !state.settings.overlayEnabled) {
    hud.className = "floating-hud";
    hud.innerHTML = "";
    return;
  }

  const s = state.settings;
  const cur = state.currentItem;
  const isRadio = Boolean(cur?.isRadio);
  const pct = !isRadio && state.duration > 0 ? (state.currentTime / state.duration) * 100 : 100;

  const row = Math.floor(s.overlayPos / 3);
  const col = s.overlayPos % 3;
  hud.style.top = row === 0 ? "72px" : row === 1 ? "50%" : "auto";
  hud.style.bottom = row === 2 ? "104px" : "auto";
  hud.style.left = col === 0 ? "24px" : col === 1 ? "50%" : "auto";
  hud.style.right = col === 2 ? "24px" : "auto";
  hud.style.transform = `translate(${col === 1 ? "-50%" : "0"}, ${row === 1 ? "-50%" : "0"})`;
  hud.style.opacity = String(s.overlayOpacity / 100);
  hud.className = "floating-hud visible";

  hud.innerHTML =
    s.overlaySize === "compact"
      ? `
        <div class="hud-pill">
          <div class="pi-art" style="width:38px;height:38px;border-radius:999px">${cur?.cover ? `<img src="${escapeHtml(cur.cover)}" alt="" />` : SVG.music}</div>
          <div class="tr-meta" style="max-width:150px">
            <span class="tr-title" style="font-size:13px" data-marquee-text="${escapeHtml(cur ? cur.title : "RuzTune")}">${cur ? escapeHtml(cur.title) : "RuzTune"}</span>
            <span class="tr-artist" style="font-size:11px">${cur ? escapeHtml(cur.artist) : "Ожидание трека"}</span>
          </div>
          <button class="pi-icon-btn primary" data-hud-act="prev">${SVG.prev}</button>
          <button class="pi-play-btn" style="width:32px;height:32px" data-hud-act="play">${state.isPlaying ? SVG.pause : SVG.play}</button>
          <button class="pi-icon-btn primary" data-hud-act="next">${SVG.next}</button>
          ${cur && !isRadio ? `<button class="pi-icon-btn dislike-btn" data-hud-act="dislike" title="Не нравится">${SVG.dislike}</button>` : ""}
          <button class="modal-close-btn" style="position:static;width:26px;height:26px" data-hud-act="close" title="Закрыть HUD">${SVG.close}</button>
        </div>
      `
      : `
        <div class="hud-card">
          <div style="display:flex;align-items:center;gap:12px">
            <div class="pi-art" style="width:52px;height:52px;border-radius:14px">${cur?.cover ? `<img src="${escapeHtml(cur.cover)}" alt="" />` : SVG.music}</div>
            <div class="tr-meta" style="flex:1">
              <span style="font-size:10px;font-weight:700;letter-spacing:0.08em;color:var(--accent)">RUZTUNE</span>
              <span class="tr-title" data-marquee-text="${escapeHtml(cur ? cur.title : "Ничего не играет")}">${cur ? escapeHtml(cur.title) : "Ничего не играет"}</span>
              <span class="tr-artist">${cur ? escapeHtml(cur.artist) : "Выберите трек"}</span>
            </div>
            ${cur && !isRadio ? `<button class="pi-icon-btn dislike-btn" data-hud-act="dislike" title="Не нравится">${SVG.dislike}</button>` : ""}
            <button class="modal-close-btn" style="position:static" data-hud-act="close" title="Закрыть HUD">${SVG.close}</button>
          </div>
          <div style="height:4px;border-radius:999px;background:var(--bg-hover);overflow:hidden">
            <div id="hudProgressFill" style="height:100%;width:${pct}%;background:var(--accent);border-radius:999px"></div>
          </div>
          <div style="display:flex;align-items:center;justify-content:center;gap:20px">
            <button class="pi-icon-btn primary" data-hud-act="prev">${SVG.prev}</button>
            <button class="pi-play-btn" style="width:36px;height:36px" data-hud-act="play">${state.isPlaying ? SVG.pause : SVG.play}</button>
            <button class="pi-icon-btn primary" data-hud-act="next">${SVG.next}</button>
          </div>
        </div>
      `;

  hud.querySelectorAll("[data-hud-act]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const act = btn.getAttribute("data-hud-act");
      if (act === "play") togglePlayPause();
      else if (act === "prev") playPrev();
      else if (act === "next") playNext(false);
      else if (act === "dislike") {
        if (state.currentItem && !state.currentItem.isRadio) applyDislike(state.currentItem, "track");
      }
      else if (act === "close") {
        state.settings.overlayEnabled = false;
        persistSettings(true);
        renderApp(false);
      }
    });
  });
  syncOverflowMarquees(hud);
}

// ===== Native VK Auth (QR / VK App Confirmation Only) =====
let vkQrPollTimer = null;
let vkQrSeq = 0;

function stopVkQrPolling(cancelBackend = false) {
  vkQrSeq++;
  clearTimeout(vkQrPollTimer);
  vkQrPollTimer = null;
  state.vkQrUrl = "";
  state.vkQrStatus = "idle";
  state.vkQrCodeBusy = false;
  if (cancelBackend) api.vkQrCancel().catch(() => {});
}

function buildQrSvg(url) {
  if (!url || typeof window.qrcode !== "function") return "";
  try {
    const qr = window.qrcode(0, "M");
    qr.addData(url);
    qr.make();
    return qr.createSvgTag({ scalable: true, margin: 1 });
  } catch {
    return "";
  }
}

async function startVkQrAuth() {
  stopVkQrPolling(false);
  const seq = ++vkQrSeq;
  state.vkQrStatus = "loading";
  state.vkError = "";
  renderVkModal();
  try {
    const res = await api.vkQrStart();
    if (seq !== vkQrSeq || !state.vkModalOpen || state.vkUser) return;
    state.vkQrUrl = res.authUrl || "";
    state.vkQrStatus = "waiting";
    renderVkModal();
    scheduleVkQrPoll(seq, 1400);
  } catch (err) {
    if (seq !== vkQrSeq) return;
    state.vkQrStatus = "error";
    state.vkError = err.message || "Не удалось создать QR-код ВКонтакте";
    renderVkModal();
  }
}

function scheduleVkQrPoll(seq, delayMs = 1600) {
  clearTimeout(vkQrPollTimer);
  vkQrPollTimer = setTimeout(() => pollVkQrAuth(seq), delayMs);
}

document.addEventListener("visibilitychange", () => {
  if (!document.hidden && state.vkModalOpen) {
    if (
      state.activeAuthProvider === "vk" &&
      !state.vkUser &&
      (state.vkQrStatus === "waiting" || state.vkQrStatus === "scanned" || state.vkQrStatus === "confirming")
    ) {
      scheduleVkQrPoll(vkQrSeq, 80);
    }
    if (state.activeAuthProvider === "yandex" && !state.ymUser && state.ymAuth.status === "waiting") {
      clearTimeout(ymPollTimer);
      ymPollTimer = setTimeout(() => pollYandexAuth(ymPollSeq), 120);
    }
    if (state.activeAuthProvider === "spotify" && !state.spUser && state.spAuth.status === "waiting") {
      clearTimeout(spPollTimer);
      spPollTimer = setTimeout(() => pollSpotifyAuth(spPollSeq), 120);
    }
  }
});

async function pollVkQrAuth(seq) {
  if (seq !== vkQrSeq || !state.vkModalOpen || state.vkUser) return;
  try {
    const res = await api.vkQrPoll();
    if (seq !== vkQrSeq || !state.vkModalOpen || state.vkUser) return;
    if (res.status === "authorized" && res.token) {
      stopVkQrPolling(false);
      connectVkWithToken(res.token, false);
      return;
    }
    if (res.status === "waiting" || res.status === "scanned" || res.status === "need_code") {
      // Never snap back from "confirming" (right after user entered the 6-digit code) to the QR screen!
      if (state.vkQrStatus === "confirming") {
        scheduleVkQrPoll(seq, 600);
        return;
      }
      const changed = state.vkQrStatus !== res.status;
      state.vkQrStatus = res.status;
      if (changed) {
        renderVkModal();
        if (res.status === "need_code") {
          setTimeout(() => document.getElementById("vkQrCodeInput")?.focus(), 40);
        }
      }
      scheduleVkQrPoll(seq, res.status === "waiting" ? 1800 : 1100);
      return;
    }
    state.vkQrStatus = res.status || "expired";
    state.vkError = res.message || "QR-код истёк. Нажмите «Обновить QR».";
    renderVkModal();
  } catch {
    if (seq === vkQrSeq && state.vkModalOpen && !state.vkUser) {
      scheduleVkQrPoll(seq, state.vkQrStatus === "confirming" ? 900 : 2500);
    }
  }
}

function openVkLoginModalForSwitch(provider = null) {
  state.activeAuthProvider = provider;
  state.vkModalOpen = true;
  state.vkError = "";
  renderVkModal();
}

// ===== Modals (5-Service Music Sources Hub + In-App Side-Window Auth Sub-Views) =====
function renderVkModal() {
  const wrap = document.getElementById("vkModalBackdrop");
  if (!state.vkModalOpen) {
    stopVkQrPolling(true);
    stopYandexPolling(true);
    stopSpotifyPolling(true);
    state.activeAuthProvider = null;
    wrap.classList.remove("open");
    wrap.setAttribute("aria-hidden", "true");
    wrap.innerHTML = "";
    return;
  }
  wrap.classList.add("open");
  wrap.setAttribute("aria-hidden", "false");
  const isMobile = Boolean(mobileLayout() || window.__RUZTUNE_PLATFORM__?.mobile);
  const sub = state.activeAuthProvider;

  // ===== HUB VIEW: All 5 Music Sources =====
  if (!sub) {
    stopVkQrPolling(false);
    stopYandexPolling(false);
    stopSpotifyPolling(false);

    const cards = [
      {
        id: "vk",
        name: "VK Музыка",
        connected: Boolean(state.vkUser),
        busy: state.vkConnecting,
        meta: state.vkUser
          ? `${getVkDisplayName(state.vkUser)} · ${state.vkTracks.length} трек.`
          : "QR-код или окно VK ID",
      },
      {
        id: "yandex",
        name: "Яндекс Музыка",
        connected: Boolean(state.ymUser),
        busy: state.ymConnecting,
        meta: state.ymUser
          ? `${state.ymUser.name} · ${state.ymTracks.length} трек.`
          : "Яндекс ID · Моя волна",
      },
      {
        id: "youtube",
        name: "YouTube Music",
        connected: Boolean(state.ytUser),
        busy: state.ytConnecting,
        meta: state.ytUser
          ? `${state.ytUser.name} · ${state.ytTracks.length} трек.`
          : "Медиатека и плейлисты",
      },
      {
        id: "soundcloud",
        name: "SoundCloud",
        connected: Boolean(state.scUser),
        busy: state.scConnecting,
        meta: state.scUser
          ? `${state.scUser.name} · ${state.scTracks.length} трек.`
          : "Лайки, плейлисты и тренды",
      },
      {
        id: "spotify",
        name: "Spotify",
        connected: Boolean(state.spUser),
        busy: state.spConnecting,
        meta: state.spUser
          ? `${state.spUser.name} · ${state.spTracks.length} трек.`
          : "Premium и Free",
        tier: state.spUser ? (state.spUser.isPremium ? "Premium" : "Free") : "",
      },
    ];

    wrap.innerHTML = `
      <div class="ios-modal providers-modal" role="dialog" aria-modal="true" aria-label="Источники музыки">
        <button class="modal-close-btn" id="closeVkModalBtn">${SVG.close}</button>

        <div style="text-align:center">
          <h2 style="font-size:22px;font-weight:800;letter-spacing:-0.03em">Источники музыки</h2>
          <p style="font-size:12.5px;color:var(--text-secondary);margin-top:4px;line-height:1.45">
            Подключите нужные сервисы — медиатека, плейлисты и поиск объединятся в одном месте.
          </p>
        </div>

        <div class="providers-grid">
          ${cards
            .map(
              (c) => `
              <div class="provider-card ${c.connected ? "connected" : ""}">
                <div class="provider-card-head">
                  <span class="provider-icon-wrap" style="width:40px;height:40px">${renderProviderLogo(c.id, 40, "prov-logo-card")}</span>
                  <div style="min-width:0;flex:1">
                    <div class="provider-card-name">${c.name}${c.tier ? `<span class="provider-tier-pill">${c.tier}</span>` : ""}</div>
                    <div class="provider-card-meta ${c.connected ? "ok" : ""}">${c.busy ? "Подключаем..." : escapeHtml(c.meta)}</div>
                  </div>
                </div>
                <div class="provider-card-actions">
                  ${
                    c.connected
                      ? `<button class="btn-glass" data-hub-refresh="${c.id}" ${c.busy ? "disabled" : ""}>${SVG.refresh}<span>Обновить</span></button>
                         <button class="btn-danger-soft" data-hub-logout="${c.id}" ${c.busy ? "disabled" : ""}>${SVG.logout}<span>Выйти</span></button>`
                      : `<button class="btn-lime" data-hub-connect="${c.id}" ${c.busy ? "disabled" : ""}><span>${c.busy ? "Загрузка..." : "Подключить"}</span></button>`
                  }
                </div>
              </div>
            `
            )
            .join("")}
        </div>

        <div class="vk-safe-note">
          <span style="color:var(--accent);display:inline-flex">${SVG.shield}</span>
          <span>Вход проходит через официальные страницы сервисов — сессии хранятся только на вашем устройстве.</span>
        </div>

        ${state.vkError ? `<div class="error-box">${escapeHtml(state.vkError)}</div>` : ""}
      </div>
    `;

    document.getElementById("closeVkModalBtn").addEventListener("click", () => {
      state.vkModalOpen = false;
      renderVkModal();
    });
    wrap.querySelectorAll("[data-hub-connect]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const id = btn.getAttribute("data-hub-connect");
        state.vkError = "";
        state.activeAuthProvider = id;
        renderVkModal();
      });
    });
    wrap.querySelectorAll("[data-hub-refresh]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const id = btn.getAttribute("data-hub-refresh");
        if (id === "vk" && state.vkToken) connectVkWithToken(state.vkToken, false);
        else if (id === "yandex") connectYandex("", false);
        else if (id === "youtube") connectYoutube("", "", false);
        else if (id === "soundcloud") connectSoundcloud("", false);
        else if (id === "spotify") connectSpotify(false);
      });
    });
    wrap.querySelectorAll("[data-hub-logout]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const id = btn.getAttribute("data-hub-logout");
        if (id === "vk") disconnectVk(false);
        else if (id === "yandex") disconnectYandex(false);
        else if (id === "youtube") disconnectYoutube(false);
        else if (id === "soundcloud") disconnectSoundcloud(false);
        else if (id === "spotify") disconnectSpotify(false);
      });
    });
    return;
  }

  // ===== SUB-VIEW: YANDEX MUSIC (Device Flow QR + Code + Side Window) =====
  if (sub === "yandex") {
    if (!state.ymUser && state.ymAuth.status === "idle") {
      void startYandexDeviceAuth();
      return;
    }
    const ymUrl = state.ymAuth.verificationUrl || "https://ya.ru/device";
    const ymQr = state.ymAuth.mode === "device" && state.ymAuth.userCode ? buildQrSvg(ymUrl) : "";
    wrap.innerHTML = `
      <div class="ios-modal vk-auth-modal" role="dialog" aria-modal="true" aria-label="Вход в Яндекс Музыку">
        <div class="provider-sub-bar">
          <button class="btn-glass" id="hubBackBtn" type="button" style="padding:6px 12px;font-size:12px;min-height:32px">${SVG.back}<span>Все сервисы</span></button>
          <button class="modal-close-btn" id="closeVkModalBtn" style="position:static">${SVG.close}</button>
        </div>

        <span class="provider-icon-wrap" style="width:54px;height:54px">${renderProviderLogo("yandex", 54, "prov-logo-hero")}</span>
        <div style="text-align:center">
          <h2 style="font-size:21px;font-weight:800;letter-spacing:-0.03em">Яндекс Музыка</h2>
          <p style="font-size:12.5px;color:var(--text-secondary);margin-top:4px;line-height:1.45">
            ${
              state.ymConnecting
                ? "Загружаем вашу медиатеку, плейлисты и Мою волну..."
                : state.ymAuth.mode === "device" && state.ymAuth.userCode
                ? "Введите код в Яндекс ID или войдите в боковом окне — подключение завершится автоматически."
                : "Войдите в свой аккаунт Яндекс ID."
            }
          </p>
        </div>

        ${
          state.ymConnecting
            ? `<div class="vk-2fa-card" style="align-items:center;text-align:center;padding:24px 16px">${renderEqWaves(true, true)}<div class="vk-2fa-title">Подключаем Яндекс Музыку...</div></div>`
            : state.ymAuth.mode === "device" && state.ymAuth.userCode
            ? `
              <div class="vk-qr-panel">
                <div class="provider-code-box" id="ymCodeCopyBox" title="Нажмите, чтобы скопировать код">${escapeHtml(state.ymAuth.userCode)}</div>
                ${!isMobile && ymQr ? `<div class="vk-qr-box" style="width:164px;height:164px">${ymQr}</div>` : ""}
                <button class="btn-lime" id="ymWebLoginBtn" type="button" style="width:100%;padding:12px;border-radius:14px">
                  Войти в окне Яндекс ID
                </button>
                <div class="vk-qr-actions">
                  <button class="btn-glass" id="ymOpenDeviceBtn" type="button" style="padding:7px 12px;font-size:12px;min-height:34px">В браузере ↗</button>
                  <button class="btn-glass" id="ymCopyCodeBtn" type="button" style="padding:7px 12px;font-size:12px;min-height:34px">${SVG.copy}<span>Код</span></button>
                  <button class="btn-glass" id="ymRefreshCodeBtn" type="button" style="padding:7px 12px;font-size:12px;min-height:34px">${SVG.refresh}<span>Новый код</span></button>
                </div>
              </div>
            `
            : `
              <button class="btn-lime" id="ymWebLoginBtn" type="button" style="width:100%;padding:13px;border-radius:14px">
                Войти в окне Яндекс ID
              </button>
            `
        }

        ${state.ymAuth.error ? `<div class="error-box">${escapeHtml(state.ymAuth.error)}</div>` : ""}
      </div>
    `;

    document.getElementById("hubBackBtn")?.addEventListener("click", () => {
      stopYandexPolling(true);
      state.activeAuthProvider = null;
      renderVkModal();
    });
    document.getElementById("closeVkModalBtn")?.addEventListener("click", () => {
      state.vkModalOpen = false;
      renderVkModal();
    });
    const copyCode = async () => {
      if (!state.ymAuth.userCode) return;
      await copyTextToClipboard(state.ymAuth.userCode);
      showToast(`Код ${state.ymAuth.userCode} скопирован`);
    };
    document.getElementById("ymCodeCopyBox")?.addEventListener("click", copyCode);
    document.getElementById("ymCopyCodeBtn")?.addEventListener("click", copyCode);
    document.getElementById("ymOpenDeviceBtn")?.addEventListener("click", async () => {
      await copyTextToClipboard(state.ymAuth.userCode);
      const res = await api.openVkUrl(ymUrl).catch(() => ({ opened: false }));
      if (!res?.opened) window.open(ymUrl, "_blank", "noopener,noreferrer");
      showToast(`Код ${state.ymAuth.userCode} скопирован — вставьте его на странице Яндекс ID`, 4600);
    });
    document.getElementById("ymWebLoginBtn")?.addEventListener("click", () => openYandexWebLogin());
    document.getElementById("ymRefreshCodeBtn")?.addEventListener("click", () => void startYandexDeviceAuth());
    return;
  }

  // ===== SUB-VIEW: YOUTUBE MUSIC (In-App Side Window + Fallback Playback) =====
  if (sub === "youtube") {
    wrap.innerHTML = `
      <div class="ios-modal vk-auth-modal" role="dialog" aria-modal="true" aria-label="Вход в YouTube Music">
        <div class="provider-sub-bar">
          <button class="btn-glass" id="hubBackBtn" type="button" style="padding:6px 12px;font-size:12px;min-height:32px">${SVG.back}<span>Все сервисы</span></button>
          <button class="modal-close-btn" id="closeVkModalBtn" style="position:static">${SVG.close}</button>
        </div>

        <span class="provider-icon-wrap" style="width:54px;height:54px">${renderProviderLogo("youtube", 54, "prov-logo-hero")}</span>
        <div style="text-align:center">
          <h2 style="font-size:21px;font-weight:800;letter-spacing:-0.03em">YouTube Music</h2>
          <p style="font-size:12.5px;color:var(--text-secondary);margin-top:4px;line-height:1.45">
            ${
              state.ytConnecting
                ? "Загружаем ваши треки и плейлисты из YouTube Music..."
                : "Войдите в аккаунт Google в боковом окне — после открытия YouTube Music библиотека подключится сама."
            }
          </p>
        </div>

        ${
          state.ytConnecting
            ? `<div class="vk-2fa-card" style="align-items:center;text-align:center;padding:24px 16px">${renderEqWaves(true, true)}<div class="vk-2fa-title">Подключаем YouTube Music...</div></div>`
            : `
              <div class="vk-qr-panel">
                ${
                  state.ytAuth.status === "waiting"
                    ? `<div class="vk-qr-status is-active"><span class="vk-qr-dot"></span><span>Ожидаем вход в боковом окне YouTube Music...</span></div>`
                    : ""
                }
                <button class="btn-lime" id="ytOpenWindowBtn" type="button" style="width:100%;padding:12px;border-radius:14px">
                  ${state.ytAuth.status === "waiting" ? "Открыть окно YouTube Music снова" : "Войти в окне YouTube Music"}
                </button>
              </div>
            `
        }

        <div class="vk-safe-note">
          <span style="color:var(--accent);display:inline-flex">${SVG.sparkles}</span>
          <span>Вход выполняется через официальную страницу Google — после авторизации библиотека и плейлисты YouTube Music появятся автоматически.</span>
        </div>

        ${state.ytAuth.error ? `<div class="error-box">${escapeHtml(state.ytAuth.error)}</div>` : ""}
      </div>
    `;

    document.getElementById("hubBackBtn")?.addEventListener("click", () => {
      state.activeAuthProvider = null;
      renderVkModal();
    });
    document.getElementById("closeVkModalBtn")?.addEventListener("click", () => {
      state.vkModalOpen = false;
      renderVkModal();
    });
    document.getElementById("ytOpenWindowBtn")?.addEventListener("click", () => void startYoutubeLogin());
    return;
  }

  // ===== SUB-VIEW: SOUNDCLOUD (In-App Side Window + Fallback Playback) =====
  if (sub === "soundcloud") {
    wrap.innerHTML = `
      <div class="ios-modal vk-auth-modal" role="dialog" aria-modal="true" aria-label="Вход в SoundCloud">
        <div class="provider-sub-bar">
          <button class="btn-glass" id="hubBackBtn" type="button" style="padding:6px 12px;font-size:12px;min-height:32px">${SVG.back}<span>Все сервисы</span></button>
          <button class="modal-close-btn" id="closeVkModalBtn" style="position:static">${SVG.close}</button>
        </div>

        <span class="provider-icon-wrap" style="width:54px;height:54px">${renderProviderLogo("soundcloud", 54, "prov-logo-hero")}</span>
        <div style="text-align:center">
          <h2 style="font-size:21px;font-weight:800;letter-spacing:-0.03em">SoundCloud</h2>
          <p style="font-size:12.5px;color:var(--text-secondary);margin-top:4px;line-height:1.45">
            ${
              state.scConnecting
                ? "Загружаем ваши лайки и плейлисты из SoundCloud..."
                : "Войдите в свой аккаунт в боковом окне SoundCloud — после входа библиотека подгрузится автоматически."
            }
          </p>
        </div>

        ${
          state.scConnecting
            ? `<div class="vk-2fa-card" style="align-items:center;text-align:center;padding:24px 16px">${renderEqWaves(true, true)}<div class="vk-2fa-title">Подключаем SoundCloud...</div></div>`
            : `
              <div class="vk-qr-panel">
                ${
                  state.scAuth.status === "waiting"
                    ? `<div class="vk-qr-status is-active"><span class="vk-qr-dot"></span><span>Ожидаем вход в боковом окне SoundCloud...</span></div>`
                    : ""
                }
                <button class="btn-lime" id="scOpenWindowBtn" type="button" style="width:100%;padding:12px;border-radius:14px">
                  ${state.scAuth.status === "waiting" ? "Открыть окно SoundCloud снова" : "Войти в окне SoundCloud"}
                </button>
              </div>
            `
        }

        <div class="vk-safe-note">
          <span style="color:var(--accent);display:inline-flex">${SVG.sparkles}</span>
          <span>После входа в SoundCloud ваши лайки, репосты и плейлисты синхронизируются автоматически.</span>
        </div>

        ${state.scAuth.error ? `<div class="error-box">${escapeHtml(state.scAuth.error)}</div>` : ""}
      </div>
    `;

    document.getElementById("hubBackBtn")?.addEventListener("click", () => {
      state.activeAuthProvider = null;
      renderVkModal();
    });
    document.getElementById("closeVkModalBtn")?.addEventListener("click", () => {
      state.vkModalOpen = false;
      renderVkModal();
    });
    document.getElementById("scOpenWindowBtn")?.addEventListener("click", () => void startSoundcloudLogin());
    return;
  }

  // ===== SUB-VIEW: SPOTIFY (In-App Side Window by Default + Browser Fallback, ZERO auto-loop!) =====
  if (sub === "spotify") {
    wrap.innerHTML = `
      <div class="ios-modal vk-auth-modal" role="dialog" aria-modal="true" aria-label="Вход в Spotify">
        <div class="provider-sub-bar">
          <button class="btn-glass" id="hubBackBtn" type="button" style="padding:6px 12px;font-size:12px;min-height:32px">${SVG.back}<span>Все сервисы</span></button>
          <button class="modal-close-btn" id="closeVkModalBtn" style="position:static">${SVG.close}</button>
        </div>

        <span class="provider-icon-wrap" style="width:54px;height:54px">${renderProviderLogo("spotify", 54, "prov-logo-hero")}</span>
        <div style="text-align:center">
          <h2 style="font-size:21px;font-weight:800;letter-spacing:-0.03em">Вход в Spotify</h2>
          <p style="font-size:12.5px;color:var(--text-secondary);margin-top:4px;line-height:1.45">
            ${
              state.spConnecting
                ? "Загружаем ваши треки и плейлисты из Spotify..."
                : "Откройте боковое окно Spotify и подтвердите вход — RuzTune сам подключит аккаунт и закроет окно."
            }
          </p>
        </div>

        ${
          state.spConnecting
            ? `<div class="vk-2fa-card" style="align-items:center;text-align:center;padding:24px 16px">${renderEqWaves(true, true)}<div class="vk-2fa-title">Подключаем Spotify...</div></div>`
            : `
              <div class="vk-qr-panel">
                ${
                  state.spAuth.status === "loading" || state.spAuth.status === "waiting"
                    ? `<div class="vk-qr-status is-active">
                         <span class="vk-qr-dot"></span>
                         <span>${state.spAuth.status === "loading" ? "Открываем окно Spotify..." : "Ожидаем подтверждение входа в Spotify..."}</span>
                       </div>`
                    : ""
                }
                <button class="btn-lime" id="spWindowBtn" type="button" style="width:100%;padding:12px;border-radius:14px">
                  ${state.spAuth.status === "waiting" ? "Открыть боковое окно снова" : "Войти в окне Spotify"}
                </button>
                <div class="vk-qr-actions">
                  <button class="btn-glass" id="spBrowserBtn" type="button" style="padding:7px 14px;font-size:12px;min-height:34px">Открыть в браузере ↗</button>
                </div>
              </div>
            `
        }

        <div class="vk-safe-note">
          <span style="color:var(--accent);display:inline-flex">${SVG.sparkles}</span>
          <span>После подтверждения входа ваши треки и плейлисты Spotify сразу появятся в коллекции.</span>
        </div>

        ${state.spAuth.error ? `<div class="error-box">${escapeHtml(state.spAuth.error)}</div>` : ""}
      </div>
    `;

    document.getElementById("hubBackBtn")?.addEventListener("click", () => {
      stopSpotifyPolling(true);
      state.activeAuthProvider = null;
      renderVkModal();
    });
    document.getElementById("closeVkModalBtn")?.addEventListener("click", () => {
      state.vkModalOpen = false;
      renderVkModal();
    });
    document.getElementById("spWindowBtn")?.addEventListener("click", () => void startSpotifyAuth("window"));
    document.getElementById("spBrowserBtn")?.addEventListener("click", () => void startSpotifyAuth("browser"));
    return;
  }

  // ===== SUB-VIEW: VK МУЗЫКА (Fixed QR + In-App Side Window + VK App) =====
  const isLoggedIn = Boolean(state.vkUser);
  if (!isLoggedIn && state.vkQrStatus === "idle") {
    void startVkQrAuth();
    return;
  }

  const qrSvg = state.vkQrUrl ? buildQrSvg(state.vkQrUrl) : "";
  const qrStatusMeta = {
    loading: { text: "Создаём QR-код VK...", active: false },
    waiting: {
      text: isMobile
        ? "Подтвердите в приложении ВК или отсканируйте QR"
        : "Отсканируйте телефоном или нажмите «Войти в окне VK ID»",
      active: false,
    },
    scanned: { text: "Отсканировано — нажмите «Подтвердить» в приложении ВК", active: true },
    need_code: { text: "Введите 6-значный код с экрана телефона", active: true },
    confirming: { text: "Код принят — завершаем вход в ВКонтакте...", active: true },
    declined: { text: "Вход отклонён", active: false },
    expired: { text: "QR-код истёк", active: false },
    error: { text: "Ошибка получения QR-кода", active: false },
  }[state.vkQrStatus] || { text: "Подготовка входа...", active: false };

  wrap.innerHTML = `
    <div class="ios-modal vk-auth-modal" role="dialog" aria-modal="true" aria-label="${isLoggedIn ? "Аккаунт ВКонтакте" : "Вход в ВКонтакте"}">
      <div class="provider-sub-bar">
        <button class="btn-glass" id="hubBackBtn" type="button" style="padding:6px 12px;font-size:12px;min-height:32px">${SVG.back}<span>Все сервисы</span></button>
        <button class="modal-close-btn" id="closeVkModalBtn" style="position:static">${SVG.close}</button>
      </div>

      ${
        isLoggedIn
          ? `
            <div style="text-align:center">
              <h2 style="font-size:22px;font-weight:800;letter-spacing:-0.03em">Аккаунт ВКонтакте</h2>
            </div>

            <div class="vk-account-card">
              ${
                state.vkUser.photo
                  ? `<img class="vk-account-avatar" src="${escapeHtml(state.vkUser.photo)}" alt="" referrerpolicy="no-referrer" />`
                  : `<div class="vk-account-avatar">${SVG.user}</div>`
              }
              <div class="tr-meta" style="flex:1">
                <span style="font-size:15px;font-weight:700">${escapeHtml(getVkDisplayName(state.vkUser))}</span>
                <span style="font-size:12px;color:var(--accent)">Подключён • ${state.vkTracks.length} треков • ${state.vkPlaylists.length} плейлистов</span>
              </div>
            </div>

            <div style="width:100%;display:flex;flex-direction:column;gap:8px">
              <button class="btn-glass" id="modalRefreshVkBtn" style="width:100%;border-radius:14px;padding:11px">
                ${SVG.refresh}<span>Обновить медиатеку VK</span>
              </button>
              <button class="btn-glass" id="modalSwitchVkBtn" style="width:100%;border-radius:14px;padding:11px">
                ${SVG.user}<span>Сменить аккаунт ВКонтакте</span>
              </button>
              <button class="btn-danger-soft" id="modalLogoutVkBtn" style="width:100%;border-radius:14px;padding:12px">
                ${SVG.logout}<span>Выйти из аккаунта</span>
              </button>
            </div>
          `
          : `
            <span class="provider-icon-wrap" style="width:54px;height:54px">${renderProviderLogo("vk", 54, "prov-logo-hero")}</span>

            <div style="text-align:center">
              <h2 style="font-size:22px;font-weight:800;letter-spacing:-0.03em">Вход в ВКонтакте</h2>
              <p style="font-size:12.5px;color:var(--text-secondary);margin-top:5px;line-height:1.45">
                Отсканируйте QR-код с телефона или подтвердите вход в боковом окне VK ID.
              </p>
            </div>

            <div class="vk-qr-panel">
              ${
                isMobile && state.vkQrUrl && state.vkQrStatus !== "need_code" && state.vkQrStatus !== "confirming"
                  ? `<button class="btn-lime" id="vkOpenAppBtn" type="button" style="width:100%;padding:13px;border-radius:15px;font-size:14.5px">
                       Подтвердить в приложении ВК ↗
                     </button>`
                  : ""
              }

              ${
                state.vkQrStatus === "need_code"
                  ? `
                    <div class="vk-2fa-card">
                      <div class="vk-2fa-title">Код подтверждения из ВК</div>
                      <div class="vk-2fa-hint">Введите 6 цифр, которые появились на экране телефона в приложении ВКонтакте.</div>
                      <input class="ios-input vk-code-input" id="vkQrCodeInput" type="text" inputmode="numeric" maxlength="8" autocomplete="one-time-code" placeholder="000 000" ${state.vkQrCodeBusy ? "disabled" : ""} />
                      <button class="btn-lime" id="vkQrCodeSubmitBtn" type="button" style="width:100%;border-radius:13px;padding:11px" ${state.vkQrCodeBusy ? "disabled" : ""}>
                        ${state.vkQrCodeBusy ? "Входим в аккаунт..." : "Подтвердить код"}
                      </button>
                    </div>
                  `
                  : state.vkQrStatus === "confirming" || state.vkConnecting
                  ? `
                    <div class="vk-2fa-card" style="align-items:center;text-align:center;padding:24px 16px">
                      <div class="vk-2fa-title">${state.vkConnecting ? "Загружаем вашу медиатеку..." : "Завершаем вход в ВКонтакте..."}</div>
                      <div class="vk-2fa-hint">${escapeHtml(state.vkStatusText || "Секунду — аккаунт подключается автоматически")}</div>
                    </div>
                  `
                  : `
                    <div class="vk-qr-box" ${isMobile ? 'style="width:176px;height:176px"' : ""}>
                      ${
                        qrSvg
                          ? qrSvg
                          : `<div class="vk-qr-loading">${
                              state.vkQrStatus === "loading"
                                ? "Генерация QR..."
                                : "Нажмите «Обновить QR»"
                            }</div>`
                      }
                    </div>
                  `
              }

              <div class="vk-qr-status ${qrStatusMeta.active ? "is-active" : ""}">
                ${state.vkQrStatus === "waiting" || state.vkQrStatus === "scanned" || state.vkQrStatus === "confirming" ? '<span class="vk-qr-dot"></span>' : ""}
                <span>${escapeHtml(qrStatusMeta.text)}</span>
              </div>

              ${
                state.vkQrStatus !== "confirming" && !state.vkConnecting
                  ? `
                    ${
                      !isMobile && state.vkQrUrl
                        ? `<button class="btn-lime" id="vkOpenSideBtn" type="button" style="width:100%;padding:11px;border-radius:14px">Войти в окне VK ID</button>`
                        : ""
                    }
                    <div class="vk-qr-actions">
                      ${
                        !isMobile && state.vkQrUrl
                          ? `<button class="btn-glass" id="vkOpenAppBtn" type="button" style="padding:7px 12px;font-size:12px;min-height:34px">В браузере ↗</button>`
                          : ""
                      }
                      ${
                        state.vkQrUrl
                          ? `<button class="btn-glass" id="vkCopyQrLinkBtn" type="button" style="padding:7px 12px;font-size:12px;min-height:34px">${SVG.copy}<span>Ссылка</span></button>`
                          : ""
                      }
                      <button class="btn-glass" id="vkRefreshQrBtn" type="button" style="padding:7px 12px;font-size:12px;min-height:34px">${SVG.refresh}<span>Обновить QR</span></button>
                    </div>
                  `
                  : ""
              }
            </div>

            <div class="vk-safe-note">
              <span style="color:var(--accent);display:inline-flex">${SVG.shield}</span>
              <span>Вход подтверждается напрямую в ВКонтакте — безопасно и с автообновлением сессии.</span>
            </div>
          `
      }

      ${state.vkError ? `<div class="error-box">${escapeHtml(state.vkError)}</div>` : ""}
    </div>
  `;

  document.getElementById("hubBackBtn")?.addEventListener("click", () => {
    stopVkQrPolling(true);
    state.activeAuthProvider = null;
    renderVkModal();
  });

  document.getElementById("closeVkModalBtn").addEventListener("click", () => {
    state.vkModalOpen = false;
    renderVkModal();
  });

  document.getElementById("modalRefreshVkBtn")?.addEventListener("click", () => {
    if (state.vkToken) {
      state.vkModalOpen = false;
      renderVkModal();
      showToast("Обновляем медиатеку VK...", 0);
      connectVkWithToken(state.vkToken, false);
    }
  });

  document.getElementById("modalLogoutVkBtn")?.addEventListener("click", () => {
    disconnectVk(false);
  });

  document.getElementById("modalSwitchVkBtn")?.addEventListener("click", async () => {
    await disconnectVk(true);
    openVkLoginModalForSwitch("vk");
  });

  document.getElementById("vkOpenSideBtn")?.addEventListener("click", async () => {
    try {
      const res = await api.vkQrOpenWindow();
      if (!res?.opened && state.vkQrUrl) {
        const b = await api.openVkUrl(state.vkQrUrl).catch(() => ({ opened: false }));
        if (!b?.opened) window.open(state.vkQrUrl, "_blank", "noopener,noreferrer");
      }
      showToast("Подтвердите вход в боковом окне VK ID", 4200);
    } catch (err) {
      showToast(`VK: ${err.message}`);
    }
  });

  document.getElementById("vkOpenAppBtn")?.addEventListener("click", async () => {
    if (!state.vkQrUrl) return;
    try {
      const res = await api.openVkUrl(state.vkQrUrl);
      if (!res?.opened) window.open(state.vkQrUrl, "_blank", "noopener,noreferrer");
      showToast("Подтвердите вход в приложении ВКонтакте и вернитесь в RuzTune", 4200);
    } catch {
      window.open(state.vkQrUrl, "_blank", "noopener,noreferrer");
    }
  });

  document.getElementById("vkCopyQrLinkBtn")?.addEventListener("click", async () => {
    if (!state.vkQrUrl) return;
    const ok = await copyTextToClipboard(state.vkQrUrl);
    showToast(ok ? "Ссылка для подтверждения скопирована" : "Скопируйте ссылку вручную");
  });

  document.getElementById("vkRefreshQrBtn")?.addEventListener("click", () => {
    void startVkQrAuth();
  });

  const submitQrCode = async () => {
    if (state.vkQrCodeBusy) return;
    const raw = (document.getElementById("vkQrCodeInput")?.value || "").replace(/\s+/g, "").trim();
    if (!raw) {
      state.vkError = "Введите 6-значный код с телефона";
      renderVkModal();
      return;
    }
    // Pause background poll while Rust verifies code & immediately completes auth exchange!
    clearTimeout(vkQrPollTimer);
    const submitSeq = ++vkQrSeq;
    state.vkQrCodeBusy = true;
    state.vkError = "";
    renderVkModal();
    try {
      const res = await api.vkQrSubmitCode(raw);
      if (submitSeq !== vkQrSeq || !state.vkModalOpen || state.vkUser) return;
      state.vkQrCodeBusy = false;
      if (res.status === "authorized" && res.token) {
        stopVkQrPolling(false);
        connectVkWithToken(res.token, false);
        return;
      }
      if (res.status === "confirming" || res.status === "accepted") {
        state.vkQrStatus = "confirming";
        state.vkStatusText = "Завершаем подтверждение в ВКонтакте...";
        renderVkModal();
        scheduleVkQrPoll(submitSeq, 450);
        return;
      }
      state.vkError = res.message || "Неверный код";
      if (res.status === "expired") state.vkQrStatus = "expired";
      renderVkModal();
      if (state.vkQrStatus === "need_code") {
        setTimeout(() => document.getElementById("vkQrCodeInput")?.focus(), 40);
        scheduleVkQrPoll(submitSeq, 1500);
      }
    } catch (err) {
      if (submitSeq !== vkQrSeq) return;
      state.vkQrCodeBusy = false;
      state.vkError = err.message || "Ошибка проверки кода";
      renderVkModal();
      if (state.vkQrStatus === "need_code") scheduleVkQrPoll(submitSeq, 1500);
    }
  };
  document.getElementById("vkQrCodeSubmitBtn")?.addEventListener("click", submitQrCode);
  document.getElementById("vkQrCodeInput")?.addEventListener("keydown", (e) => {
    if (e.key === "Enter") submitQrCode();
  });
}

function renderPlaylistModal() {
  const wrap = document.getElementById("playlistModalBackdrop");
  if (!state.playlistModalOpen) {
    wrap.classList.remove("open");
    wrap.setAttribute("aria-hidden", "true");
    wrap.innerHTML = "";
    state.playlistModalCreatedLink = "";
    state.playlistModalCreatedTitle = "";
    state.playlistModalCreatedId = "";
    state.playlistModalBusy = false;
    return;
  }
  wrap.classList.add("open");
  wrap.setAttribute("aria-hidden", "false");
  const isSharedMode = state.playlistModalMode === "shared";

  wrap.innerHTML = `
    <div class="ios-modal" role="dialog" aria-modal="true" style="max-width:440px">
      <button class="modal-close-btn" id="closePlModalBtn">${SVG.close}</button>

      ${
        state.playlistModalCreatedLink
          ? `
            <div style="text-align:center">
              <div class="ios-eyebrow">ОБЩАЯ ПАПКА СОЗДАНА</div>
              <h2 style="font-size:21px;font-weight:800">${escapeHtml(state.playlistModalCreatedTitle)}</h2>
              <p style="font-size:12.5px;color:var(--text-secondary);margin-top:6px;line-height:1.45">
                Отправьте эту ссылку друзьям — они вставят её в RuzTune и сразу увидят все треки в папке (подгружаются из VK).
              </p>
            </div>
            <div class="share-link-box">
              <input class="share-link-input" id="createdShareLinkInput" type="text" readonly value="${escapeHtml(state.playlistModalCreatedLink)}" />
              <button class="btn-lime" id="copyCreatedLinkBtn" style="padding:8px 14px;font-size:12.5px">${SVG.copy}<span>Копировать</span></button>
            </div>
            <button class="btn-glass" id="openCreatedSharedBtn" style="width:100%;border-radius:14px">Открыть папку</button>
          `
          : `
            <div style="text-align:center">
              <h2 style="font-size:20px;font-weight:800">Новая папка / плейлист</h2>
              <p style="font-size:12px;color:var(--text-secondary);margin-top:4px">
                Создайте личный плейлист или общую папку для 2+ человек
              </p>
            </div>

            <div class="ios-segmented" style="width:100%">
              <button class="seg-btn ${!isSharedMode ? "active" : ""}" id="plModeLocalBtn" type="button">Личная</button>
              <button class="seg-btn ${isSharedMode ? "active" : ""}" id="plModeSharedBtn" type="button">Общая (2+ чел.)</button>
            </div>

            <input class="ios-input" id="newPlNameInput" type="text" placeholder="${isSharedMode ? "Название общей папки..." : "Название плейлиста..."}" autofocus />

            ${
              isSharedMode
                ? `<p style="font-size:11.5px;color:var(--text-secondary);text-align:center;line-height:1.4">
                     После создания появится ссылка-приглашение. Все треки подгружаются из VK — новый участник сразу увидит добавленные ранее песни.
                   </p>`
                : ""
            }

            <button class="btn-lime" id="confirmCreatePlBtn" style="width:100%;border-radius:14px" ${state.playlistModalBusy ? "disabled" : ""}>
              ${state.playlistModalBusy ? "Создаём..." : isSharedMode ? "Создать общую папку" : "Создать плейлист"}
            </button>

            <div class="modal-divider">или присоединиться к общей папке</div>

            <div style="width:100%;display:flex;flex-direction:column;gap:8px">
              <input class="ios-input" id="joinSharedLinkInput" type="text" placeholder="Вставьте ссылку или код папки другого человека..." />
              <button class="btn-glass" id="confirmJoinSharedBtn" style="width:100%;border-radius:14px" ${state.playlistModalBusy ? "disabled" : ""}>
                ${SVG.users}<span>Присоединиться по ссылке</span>
              </button>
            </div>
          `
      }
    </div>
  `;

  document.getElementById("closePlModalBtn").addEventListener("click", () => {
    state.playlistModalOpen = false;
    renderPlaylistModal();
  });

  document.getElementById("copyCreatedLinkBtn")?.addEventListener("click", async () => {
    const ok = await copyTextToClipboard(state.playlistModalCreatedLink);
    showToast(ok ? "Ссылка на общую папку скопирована!" : "Скопируйте ссылку из поля");
  });

  document.getElementById("openCreatedSharedBtn")?.addEventListener("click", () => {
    const plId = state.playlistModalCreatedId;
    state.playlistModalOpen = false;
    renderPlaylistModal();
    if (plId) openPlaylist(plId);
  });

  document.getElementById("plModeLocalBtn")?.addEventListener("click", () => {
    state.playlistModalMode = "local";
    renderPlaylistModal();
  });
  document.getElementById("plModeSharedBtn")?.addEventListener("click", () => {
    state.playlistModalMode = "shared";
    renderPlaylistModal();
  });

  const submitCreate = async () => {
    if (state.playlistModalBusy) return;
    const title = (document.getElementById("newPlNameInput")?.value || "").trim();
    if (!title) {
      showToast("Введите название папки");
      return;
    }
    if (state.playlistModalMode === "shared") {
      state.playlistModalBusy = true;
      renderPlaylistModal();
      try {
        const res = await api.createSharedFolder(title, getCurrentUserLabel(), []);
        const folder = res.folder;
        const shareUrl = res.shareUrl || `https://ruzzik-off.github.io/ruztune/?folder=${folder.id}`;
        const newPl = {
          id: `shared_${folder.id}`,
          sharedId: folder.id,
          title: folder.title || title,
          source: "shared",
          shareUrl,
          members: folder.members || [getCurrentUserLabel()],
          trackCount: 0,
          trackIds: [],
        };
        state.customPlaylists.unshift(newPl);
        state.sharedFolderTracks[newPl.id] = [];
        await api.saveCustomPlaylists(state.customPlaylists).catch(() => {});
        state.playlistModalBusy = false;
        state.playlistModalCreatedLink = shareUrl;
        state.playlistModalCreatedTitle = newPl.title;
        state.playlistModalCreatedId = newPl.id;
        renderPlaylistModal();
        renderApp(false);
        showToast(`Общая папка «${newPl.title}» создана!`);
      } catch (err) {
        state.playlistModalBusy = false;
        renderPlaylistModal();
        showToast(`Ошибка создания общей папки: ${err.message}`);
      }
      return;
    }

    state.customPlaylists.unshift({ id: `pl_${Date.now()}`, title, trackIds: [], source: "local" });
    await api.saveCustomPlaylists(state.customPlaylists).catch(() => {});
    state.playlistModalOpen = false;
    renderPlaylistModal();
    renderApp(false);
    showToast(`Плейлист «${title}» создан`);
  };

  const submitJoin = async () => {
    if (state.playlistModalBusy) return;
    const link = (document.getElementById("joinSharedLinkInput")?.value || "").trim();
    if (!link) {
      showToast("Вставьте ссылку или код общей папки");
      return;
    }
    state.playlistModalBusy = true;
    renderPlaylistModal();
    try {
      const res = await api.joinSharedFolder(link, getCurrentUserLabel(), state.vkToken || "");
      const folder = res.folder;
      const plId = `shared_${folder.id}`;
      const shareUrl = res.shareUrl || `https://ruzzik-off.github.io/ruztune/?folder=${folder.id}`;
      const resolved = dedupeTracks(res.tracks || []);
      let existing = state.customPlaylists.find((p) => p.id === plId || p.sharedId === folder.id);
      if (existing) {
        existing.title = folder.title || existing.title;
        existing.members = folder.members || existing.members || [];
        existing.trackCount = resolved.length;
        existing.shareUrl = shareUrl;
      } else {
        existing = {
          id: plId,
          sharedId: folder.id,
          title: folder.title || "Общая папка",
          source: "shared",
          shareUrl,
          members: folder.members || [],
          trackCount: resolved.length,
          trackIds: [],
        };
        state.customPlaylists.unshift(existing);
      }
      state.sharedFolderTracks[existing.id] = resolved;
      await api.saveCustomPlaylists(state.customPlaylists).catch(() => {});
      state.playlistModalBusy = false;
      state.playlistModalOpen = false;
      renderPlaylistModal();
      state.activeMixView = null;
      state.activePlaylistId = existing.id;
      state.tab = "library";
      state.renderedTrackLimit = 90;
      renderApp(true);
      showToast(`Вы присоединились к «${existing.title}» (${resolved.length} трек.)`, 4000);
    } catch (err) {
      state.playlistModalBusy = false;
      renderPlaylistModal();
      showToast(`Не удалось присоединиться: ${err.message}`);
    }
  };

  document.getElementById("confirmCreatePlBtn")?.addEventListener("click", submitCreate);
  document.getElementById("newPlNameInput")?.addEventListener("keydown", (e) => { if (e.key === "Enter") submitCreate(); });
  document.getElementById("confirmJoinSharedBtn")?.addEventListener("click", submitJoin);
  document.getElementById("joinSharedLinkInput")?.addEventListener("keydown", (e) => { if (e.key === "Enter") submitJoin(); });
}

function renderShareFolderModal() {
  const wrap = document.getElementById("shareFolderModalBackdrop");
  if (!wrap) return;
  if (!state.shareFolderModalPlId) {
    wrap.classList.remove("open");
    wrap.setAttribute("aria-hidden", "true");
    wrap.innerHTML = "";
    return;
  }
  const pl = state.customPlaylists.find((p) => p.id === state.shareFolderModalPlId);
  if (!pl || pl.source !== "shared" || !pl.sharedId) {
    state.shareFolderModalPlId = null;
    wrap.classList.remove("open");
    wrap.setAttribute("aria-hidden", "true");
    wrap.innerHTML = "";
    return;
  }
  const shareUrl = pl.shareUrl || `https://ruzzik-off.github.io/ruztune/?folder=${pl.sharedId}`;
  const members = pl.members || [];
  wrap.classList.add("open");
  wrap.setAttribute("aria-hidden", "false");
  wrap.innerHTML = `
    <div class="ios-modal" role="dialog" aria-modal="true" style="max-width:440px">
      <button class="modal-close-btn" id="closeShareFolderBtn">${SVG.close}</button>
      <div style="text-align:center">
        <div class="ios-eyebrow">ОБЩАЯ ПАПКА • ПРИГЛАСИТЬ</div>
        <h2 style="font-size:21px;font-weight:800">${escapeHtml(pl.title)}</h2>
        <p style="font-size:12.5px;color:var(--text-secondary);margin-top:5px;line-height:1.45">
          Скопируйте ссылку и отправьте друзьям. После вставки в RuzTune они сразу увидят все добавленные треки и смогут добавлять свои.
        </p>
      </div>

      <div class="share-link-box">
        <input class="share-link-input" id="shareFolderLinkInput" type="text" readonly value="${escapeHtml(shareUrl)}" />
        <button class="btn-lime" id="copyShareFolderBtn" style="padding:8px 14px;font-size:12.5px">${SVG.copy}<span>Копировать</span></button>
      </div>

      <div style="width:100%;display:flex;align-items:center;justify-content:space-between;font-size:12px;color:var(--text-secondary);padding:0 4px">
        <span>Код папки: <strong style="color:var(--text-primary);font-family:ui-monospace,monospace">${escapeHtml(pl.sharedId)}</strong></span>
        <button class="btn-glass" id="copyShareCodeBtn" style="padding:5px 11px;font-size:11.5px;min-height:30px">Код</button>
      </div>

      ${
        members.length > 0
          ? `<div style="width:100%;padding:12px 14px;border-radius:14px;background:var(--bg-elevated);border:1px solid var(--border)">
               <div style="font-size:11px;font-weight:700;letter-spacing:0.06em;color:var(--text-muted);text-transform:uppercase;margin-bottom:6px">Участники (${members.length})</div>
               <div style="font-size:13px;color:var(--text-primary);line-height:1.5">${members.map((m) => escapeHtml(m)).join(" • ")}</div>
             </div>`
          : ""
      }
    </div>
  `;

  document.getElementById("closeShareFolderBtn")?.addEventListener("click", () => {
    state.shareFolderModalPlId = null;
    renderShareFolderModal();
  });
  document.getElementById("copyShareFolderBtn")?.addEventListener("click", async () => {
    const ok = await copyTextToClipboard(shareUrl);
    showToast(ok ? "Ссылка скопирована!" : "Скопируйте ссылку вручную");
  });
  document.getElementById("copyShareCodeBtn")?.addEventListener("click", async () => {
    const ok = await copyTextToClipboard(pl.sharedId);
    showToast(ok ? `Код ${pl.sharedId} скопирован!` : "Скопируйте код вручную");
  });
}

function renderAddToPlaylistModal() {
  const wrap = document.getElementById("addToPlModalBackdrop");
  if (!state.addToPlTrackId) {
    wrap.classList.remove("open");
    wrap.setAttribute("aria-hidden", "true");
    wrap.innerHTML = "";
    return;
  }
  const track = getAllTracksMap().get(state.addToPlTrackId);
  if (!track) {
    state.addToPlTrackId = null;
    wrap.classList.remove("open");
    wrap.setAttribute("aria-hidden", "true");
    wrap.innerHTML = "";
    return;
  }
  wrap.classList.add("open");
  wrap.setAttribute("aria-hidden", "false");
  const isInLib = Boolean(findInProviderLibrary(track));
  const canProvOp = isStreamProviderTrack(track);
  const provName = getSourceLabel(track.source);
  wrap.innerHTML = `
    <div class="ios-modal" role="dialog" aria-modal="true" style="max-width:430px">
      <button class="modal-close-btn" id="closeAddToPlBtn">${SVG.close}</button>
      <div style="text-align:center">
        <h2 style="font-size:19px;font-weight:800">Добавить трек</h2>
        <p style="font-size:12.5px;color:var(--text-secondary);margin-top:4px">${escapeHtml(track.title)} — ${escapeHtml(track.artist)}</p>
      </div>

      ${
        canProvOp
          ? `
            <button class="${isInLib ? "btn-glass" : "btn-lime"}" id="modalToggleVkBtn" style="width:100%;border-radius:14px;padding:12px 16px">
              ${isInLib ? `${SVG.trash}<span>Убрать из ${escapeHtml(provName)}</span>` : `${SVG.plus}<span>Добавить в ${escapeHtml(provName)}</span>`}
            </button>
          `
          : ""
      }

      <div class="track-quick-discover-row">
        <button class="btn-glass" id="modalTrackRadioBtn" type="button" style="flex:1;border-radius:12px;padding:9px 10px;font-size:12px">${SVG.sparkles}<span>Волна по треку</span></button>
        ${
          track.artist
            ? `<button class="btn-glass" id="modalTrackArtistBtn" type="button" style="flex:1;border-radius:12px;padding:9px 10px;font-size:12px">${SVG.user}<span>Исполнитель</span></button>`
            : ""
        }
      </div>

      <div style="width:100%;font-size:11.5px;font-weight:700;letter-spacing:0.06em;color:var(--text-muted);text-transform:uppercase;margin-top:2px">Или в плейлист</div>

      <div style="width:100%;display:flex;flex-direction:column;gap:6px;max-height:220px;overflow-y:auto">
        ${
          state.customPlaylists.length === 0
            ? `<div style="font-size:12.5px;color:var(--text-muted);text-align:center;padding:10px">Создайте свой первый плейлист ниже</div>`
            : state.customPlaylists
                .map((pl) => {
                  const isShared = pl.source === "shared";
                  const sharedList = isShared ? (state.sharedFolderTracks[pl.id] || []) : [];
                  const has = isShared
                    ? sharedList.some((t) => t.id === track.id || (trackNormKey(t) && trackNormKey(t) === trackNormKey(track)))
                    : (pl.trackIds || []).includes(track.id);
                  const cnt = isShared ? (sharedList.length || pl.trackCount || 0) : (pl.trackIds || []).length;
                  return `<div class="hotkey-row" data-toggle-track-pl="${pl.id}"><span style="display:inline-flex;align-items:center;gap:6px">${isShared ? SVG.users : SVG.folder}<span>${escapeHtml(pl.title)} (${cnt})</span></span><span class="hotkey-kbd">${has ? "✓ В папке" : "+ Добавить"}</span></div>`;
                })
                .join("")
        }
      </div>
      <div style="width:100%;display:flex;gap:8px">
        <input class="ios-input" id="quickNewPlInput" type="text" placeholder="Новый плейлист..." />
        <button class="btn-lime" id="quickNewPlBtn" style="padding:10px 16px;border-radius:12px">${SVG.plus}</button>
      </div>
    </div>
  `;
  document.getElementById("modalToggleVkBtn")?.addEventListener("click", async () => {
    await toggleTrackInVk(track);
    renderAddToPlaylistModal();
  });
  document.getElementById("modalTrackRadioBtn")?.addEventListener("click", () => {
    state.addToPlTrackId = null;
    renderAddToPlaylistModal();
    openDiscoverSection("similar", {
      id: `track_${String(track.id || Date.now()).replace(/[^a-zA-Z0-9_]/g, "").slice(0, 24)}`,
      title: `Волна: ${track.title}`,
      query: `${track.artist || ""} ${track.title || ""}`.trim(),
    });
  });
  document.getElementById("modalTrackArtistBtn")?.addEventListener("click", () => {
    const artStr = track.artist || "";
    const src = track.source || "";
    state.addToPlTrackId = null;
    renderAddToPlaylistModal();
    if (artStr) handleArtistClick(artStr, src);
  });
  document.getElementById("closeAddToPlBtn").addEventListener("click", () => {
    state.addToPlTrackId = null;
    renderAddToPlaylistModal();
  });
  wrap.querySelectorAll("[data-toggle-track-pl]").forEach((row) => {
    row.addEventListener("click", async () => {
      const pl = state.customPlaylists.find((p) => p.id === row.getAttribute("data-toggle-track-pl"));
      if (!pl) return;
      if (pl.source === "shared" && pl.sharedId) {
        if (track.source === "local") {
          showToast("В общую папку можно добавлять треки из музыкальных сервисов");
          return;
        }
        const sharedList = state.sharedFolderTracks[pl.id] || [];
        const existing = sharedList.find((t) => t.id === track.id || (trackNormKey(t) && trackNormKey(t) === trackNormKey(track)));
        try {
          if (existing) {
            const key = existing.sharedKey || (existing.vkOwnerId && existing.vkAudioId ? `vk_${existing.vkOwnerId}_${existing.vkAudioId}` : existing.id);
            const res = await api.removeSharedFolderTrack(pl.sharedId, key);
            state.sharedFolderTracks[pl.id] = sharedList.filter((t) => t !== existing);
            if (res.folder) pl.trackCount = (res.folder.tracks || []).length;
            showToast(`Убрано из общей папки «${pl.title}»`);
          } else {
            const meta = toSharedTrackMeta(track);
            const res = await api.addSharedFolderTrack(pl.sharedId, meta, getCurrentUserLabel());
            state.sharedFolderTracks[pl.id] = [{ ...track, sharedKey: meta.key, addedBy: getCurrentUserLabel() }, ...sharedList];
            if (res.folder) {
              pl.trackCount = (res.folder.tracks || []).length;
              pl.members = res.folder.members || pl.members || [];
            }
            showToast(`Добавлено в общую папку «${pl.title}» (увидят все участники)`);
          }
          await api.saveCustomPlaylists(state.customPlaylists).catch(() => {});
          renderAddToPlaylistModal();
          if (state.activePlaylistId === pl.id) renderApp(false);
        } catch (err) {
          showToast(`Ошибка синхронизации: ${err.message}`);
        }
        return;
      }

      const list = pl.trackIds || [];
      if (list.includes(track.id)) {
        pl.trackIds = list.filter((id) => id !== track.id);
        showToast(`Убрано из «${pl.title}»`);
      } else {
        pl.trackIds = [track.id, ...list];
        if (track.source && track.source !== "local") state.likedTracksCache[track.id] = track;
        showToast(`Добавлено в «${pl.title}»`);
      }
      await api.saveCustomPlaylists(state.customPlaylists).catch(() => {});
      renderAddToPlaylistModal();
      renderApp(false);
    });
  });
  document.getElementById("quickNewPlBtn").addEventListener("click", async () => {
    const title = (document.getElementById("quickNewPlInput")?.value || "").trim();
    if (!title) return;
    state.customPlaylists.unshift({ id: `pl_${Date.now()}`, title, trackIds: [track.id], source: "local" });
    await api.saveCustomPlaylists(state.customPlaylists).catch(() => {});
    state.addToPlTrackId = null;
    renderAddToPlaylistModal();
    renderApp(false);
    showToast(`Создан плейлист «${title}»`);
  });
}

function renderMixPrefsModal() {
  const wrap = document.getElementById("mixPrefsModalBackdrop");
  if (!wrap) return;
  if (!state.mixPrefsModalOpen) {
    wrap.classList.remove("open");
    wrap.setAttribute("aria-hidden", "true");
    wrap.innerHTML = "";
    return;
  }
  const d = state.mixPrefsDraft || { ...(state.settings.mixPrefs || DEFAULT_SETTINGS.mixPrefs) };
  state.mixPrefsDraft = d;
  wrap.classList.add("open");
  wrap.setAttribute("aria-hidden", "false");

  const moods = [
    { id: "happy", label: "Радостно", icon: "☀️" },
    { id: "sad", label: "Грустно", icon: "🌙" },
    { id: "active", label: "Активно", icon: "🔥" },
    { id: "calm", label: "Спокойно", icon: "✨" },
  ];
  const fams = [
    { id: "familiar", label: "Знакомое" },
    { id: "unfamiliar", label: "Незнакомое" },
    { id: "new", label: "Новинки" },
  ];
  const langs = [
    { id: "ru", label: "Русский" },
    { id: "foreign", label: "Иностранный" },
    { id: "instrumental", label: "Без слов" },
  ];

  wrap.innerHTML = `
    <div class="ios-modal mix-tune-modal" role="dialog" aria-modal="true" aria-label="Настроить рекомендации">
      <button class="modal-close-btn" id="closeMixPrefsBtn">${SVG.close}</button>
      <div class="mix-tune-hdr">
        <h2 style="font-size:21px;font-weight:800;letter-spacing:-0.02em">Настроить микс</h2>
        <p style="font-size:12px;color:var(--text-secondary);margin-top:4px">Применяется ко всем подключённым сервисам · Без выбора останутся стандартные рекомендации</p>
      </div>

      <div>
        <div class="tune-sec-label">Настроение</div>
        <div class="mood-tile-grid">
          ${moods
            .map(
              (m) => `
              <button class="mood-tile ${d.mood === m.id ? "active" : ""}" data-tune-mood="${m.id}" type="button">
                <span class="mood-tile-box">${m.icon}</span>
                <span>${m.label}</span>
              </button>
            `
            )
            .join("")}
        </div>
      </div>

      <div>
        <div class="tune-sec-label">Узнаваемость</div>
        <div class="tune-pills">
          ${fams
            .map(
              (f) => `<button class="tune-pill ${d.familiarity === f.id ? "active" : ""}" data-tune-fam="${f.id}" type="button">${f.label}</button>`
            )
            .join("")}
        </div>
      </div>

      <div>
        <div class="tune-sec-label">Язык</div>
        <div class="tune-pills">
          ${langs
            .map(
              (l) => `<button class="tune-pill ${d.language === l.id ? "active" : ""}" data-tune-lang="${l.id}" type="button">${l.label}</button>`
            )
            .join("")}
        </div>
      </div>

      <div style="display:grid;grid-template-columns:1fr 1.25fr;gap:10px;margin-top:4px">
        <button class="btn-glass" id="resetMixPrefsBtn" type="button" style="border-radius:14px">Сбросить</button>
        <button class="btn-lime" id="applyMixPrefsBtn" type="button" style="border-radius:14px">Применить</button>
      </div>
    </div>
  `;

  wrap.querySelector("#closeMixPrefsBtn")?.addEventListener("click", () => {
    state.mixPrefsModalOpen = false;
    state.mixPrefsDraft = null;
    renderMixPrefsModal();
  });
  wrap.querySelectorAll("[data-tune-mood]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const val = btn.getAttribute("data-tune-mood");
      d.mood = d.mood === val ? "" : val;
      renderMixPrefsModal();
    });
  });
  wrap.querySelectorAll("[data-tune-fam]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const val = btn.getAttribute("data-tune-fam");
      d.familiarity = d.familiarity === val ? "" : val;
      renderMixPrefsModal();
    });
  });
  wrap.querySelectorAll("[data-tune-lang]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const val = btn.getAttribute("data-tune-lang");
      d.language = d.language === val ? "" : val;
      renderMixPrefsModal();
    });
  });
  wrap.querySelector("#resetMixPrefsBtn")?.addEventListener("click", () => {
    state.mixPrefsDraft = { mood: "", familiarity: "", language: "" };
    renderMixPrefsModal();
  });
  wrap.querySelector("#applyMixPrefsBtn")?.addEventListener("click", () => {
    state.settings.mixPrefs = { ...d };
    state.mixPrefsModalOpen = false;
    state.mixPrefsDraft = null;
    persistSettings(true);
    renderMixPrefsModal();
    showToast(hasCustomMixPrefs() ? "Применяем настройки рекомендаций..." : "Возвращены стандартные рекомендации");
    loadDailyMixes(true);
  });
}

// ===== Main Render (Flicker-Free Persistent Slots + Progressive Track List) =====
let trackListObserver = null;
let lastTopBarAuthKey = null;

function ensureLayoutSlots() {
  const shell = document.getElementById("appShell");
  if (!document.getElementById("viewSlot")) {
    shell.innerHTML = `
      <div id="topbarSlot" class="layout-slot"></div>
      <div class="ios-body">
        <div id="sidebarSlot" class="layout-slot"></div>
        <div class="desktop-main-col">
          <div class="desktop-stage-row">
            <div id="viewSlot" class="layout-slot"></div>
          </div>
          <div id="dockSlot" class="layout-slot"></div>
        </div>
      </div>
    `;
  }
}

function appendMoreTrackRows() {
  const listEl = document.getElementById("activeTrackList");
  const sentinel = document.getElementById("trackListSentinel");
  if (!listEl || !sentinel) return;
  const full = getDisplayedTracks();
  const offset = Number(sentinel.getAttribute("data-next-offset") || 0);
  if (offset >= full.length) {
    sentinel.remove();
    return;
  }
  const activeCustomPl = state.customPlaylists.find((p) => p.id === state.activePlaylistId);
  const isSharedPl = Boolean(activeCustomPl && activeCustomPl.source === "shared");
  const activeMix = state.activeMixView;
  const opts = {
    isCustomPl: Boolean(activeCustomPl && !isSharedPl),
    isSharedPl,
    allowDelete: !activeMix,
    fromMix: Boolean(activeMix),
  };
  const nextChunk = full.slice(offset, offset + 100);
  const frag = document.createElement("div");
  frag.innerHTML = nextChunk.map((t, i) => renderSingleTrackRowHtml(t, offset + i, opts)).join("");
  while (frag.firstElementChild) listEl.appendChild(frag.firstElementChild);

  const newOffset = offset + nextChunk.length;
  state.renderedTrackLimit = Math.max(state.renderedTrackLimit, newOffset);
  if (newOffset >= full.length) {
    sentinel.remove();
    if (trackListObserver) {
      trackListObserver.disconnect();
      trackListObserver = null;
    }
  } else {
    sentinel.setAttribute("data-next-offset", String(newOffset));
    const btn = sentinel.querySelector("#loadMoreTracksBtn");
    if (btn) btn.textContent = `Показать ещё (${full.length - newOffset})`;
  }
}

function attachTrackListObserver() {
  if (trackListObserver) {
    trackListObserver.disconnect();
    trackListObserver = null;
  }
  const sentinel = document.getElementById("trackListSentinel");
  if (!sentinel) return;
  sentinel.querySelector("#loadMoreTracksBtn")?.addEventListener("click", appendMoreTrackRows);
  const scrollRoot = document.querySelector("#viewSlot .glass-panel") || null;
  if ("IntersectionObserver" in window) {
    trackListObserver = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) appendMoreTrackRows();
      },
      { root: scrollRoot, rootMargin: "420px 0px" }
    );
    trackListObserver.observe(sentinel);
  }
}

function bindTopBarEvents() {
  const topSlot = document.getElementById("topbarSlot");
  if (!topSlot) return;

  topSlot.querySelectorAll("[data-tab]").forEach((el) => {
    el.addEventListener("click", () => {
      const nxt = el.getAttribute("data-tab");
      const sameCleanTab = state.tab === nxt && !state.activePlaylistId && !state.activeMixView;
      if (sameCleanTab) return;
      state.tab = nxt;
      state.activePlaylistId = null;
      state.activeMixView = null;
      state.colorWheelOpen = false;
      state.recordingHotkey = null;
      state.renderedTrackLimit = 90;
      if (nxt === "collections") {
        if (state.radioStations.length === 0) loadRadioStations();
        if (!state.mixes) loadDailyMixes(false);
      }
      renderApp(true);
    });
  });

  topSlot.querySelector("#toggleSidebarBtn")?.addEventListener("click", () => {
    state.sidebarCollapsed = !state.sidebarCollapsed;
    renderSidebarSlot();
  });

  topSlot.querySelector("#topUserBtn")?.addEventListener("click", () => {
    state.activeAuthProvider = null;
    state.vkModalOpen = true;
    state.vkError = "";
    renderVkModal();
  });

  const gSearch = topSlot.querySelector("#globalSearchInput");
  if (gSearch) {
    gSearch.addEventListener("input", () => {
      const val = gSearch.value;
      state.searchQuery = val;
      topSlot.querySelector("#clearGlobalSearchBtn")?.classList.toggle("hidden", !val.length);
      const mInp = document.getElementById("musicSearchInput");
      if (mInp && mInp.value !== val) mInp.value = val;
      if (state.tab !== "search") {
        state.tab = "search";
        renderApp(false);
      } else {
        updateSearchResultsInPlace();
      }
      clearTimeout(vkSearchTimer);
      vkSearchTimer = setTimeout(() => performMusicSearch(val), 320);
    });
    gSearch.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        clearTimeout(vkSearchTimer);
        const val = gSearch.value;
        state.searchQuery = val;
        if (state.tab !== "search") {
          state.tab = "search";
          renderApp(false);
        }
        performMusicSearch(val);
      }
    });
  }
  topSlot.querySelector("#clearGlobalSearchBtn")?.addEventListener("click", () => {
    state.searchQuery = "";
    state.vkSearchResults = [];
    state.vkSearching = false;
    const gInp = topSlot.querySelector("#globalSearchInput");
    const mInp = document.getElementById("musicSearchInput");
    if (gInp) { gInp.value = ""; gInp.focus(); }
    if (mInp) mInp.value = "";
    topSlot.querySelector("#clearGlobalSearchBtn")?.classList.add("hidden");
    updateSearchResultsInPlace();
  });
}

function syncTopBarActiveState() {
  const topSlot = document.getElementById("topbarSlot");
  if (!topSlot) return;
  const authKey = [
    state.vkUser ? `vk:${state.vkUser.id}:${getVkFirstName(state.vkUser)}` : "",
    state.ymUser ? `ym:${state.ymUser.uid}:${state.ymUser.name}` : "",
    state.ytUser ? `yt:${state.ytUser.id}:${state.ytUser.name}` : "",
    state.scUser ? `sc:${state.scUser.id}:${state.scUser.name}` : "",
    state.spUser ? `sp:${state.spUser.id}:${state.spUser.name}` : "",
  ].join("|") || "anon";
  if (!topSlot.firstElementChild || lastTopBarAuthKey !== authKey) {
    lastTopBarAuthKey = authKey;
    topSlot.innerHTML = renderTopBar();
    bindTopBarEvents();
    return;
  }
  topSlot.querySelectorAll(".ftab[data-tab]").forEach((b) => {
    b.classList.toggle("active", b.getAttribute("data-tab") === state.tab);
  });
  topSlot.querySelectorAll(".icon-glass-btn[data-tab]").forEach((b) => {
    b.classList.toggle("active", b.getAttribute("data-tab") === state.tab);
  });
  const gInp = topSlot.querySelector("#globalSearchInput");
  if (gInp && document.activeElement !== gInp && gInp.value !== state.searchQuery) {
    gInp.value = state.searchQuery;
  }
  topSlot.querySelector("#clearGlobalSearchBtn")?.classList.toggle("hidden", !state.searchQuery.length);
}

function renderSidebarSlot() {
  const sbSlot = document.getElementById("sidebarSlot");
  if (!sbSlot) return;
  const prevPlScroll = sbSlot.querySelector(".sb-pl-collapsible")?.scrollTop || 0;
  const prevSbScroll = sbSlot.querySelector(".ios-sidebar")?.scrollTop || 0;
  sbSlot.innerHTML = renderSidebar();
  if (prevPlScroll) {
    const plEl = sbSlot.querySelector(".sb-pl-collapsible");
    if (plEl) plEl.scrollTop = prevPlScroll;
  }
  if (prevSbScroll) {
    const sbEl = sbSlot.querySelector(".ios-sidebar");
    if (sbEl) sbEl.scrollTop = prevSbScroll;
  }
  bindSidebarEvents(sbSlot);
}

function bindSidebarEvents(sbSlot) {
  sbSlot.querySelector("#sbToggleCollapseBtn")?.addEventListener("click", (e) => {
    e.stopPropagation();
    state.sidebarCollapsed = !state.sidebarCollapsed;
    renderSidebarSlot();
  });
  sbSlot.querySelectorAll("[data-tab]").forEach((el) => {
    el.addEventListener("click", () => {
      const nxt = el.getAttribute("data-tab");
      state.tab = nxt;
      state.activePlaylistId = null;
      state.activeMixView = null;
      state.colorWheelOpen = false;
      state.recordingHotkey = null;
      state.renderedTrackLimit = 90;
      if (nxt === "collections") {
        if (state.radioStations.length === 0) loadRadioStations();
        if (!state.mixes) loadDailyMixes(false);
      }
      renderApp(true);
    });
  });
  sbSlot.querySelector("#togglePlaylistsCollapseBtn")?.addEventListener("click", (e) => {
    if (e.target.closest("#sbCreatePlBtn")) return;
    state.settings.playlistsCollapsed = !state.settings.playlistsCollapsed;
    persistSettings(true);
    renderSidebarSlot();
  });
  sbSlot.querySelector("#sbCreatePlBtn")?.addEventListener("click", (e) => {
    e.stopPropagation();
    state.playlistModalOpen = true;
    renderPlaylistModal();
  });
  sbSlot.querySelector("#sbVkCard")?.addEventListener("click", () => {
    state.activeAuthProvider = null;
    state.vkModalOpen = true;
    state.vkError = "";
    renderVkModal();
  });
  sbSlot.querySelectorAll("[data-sb-filter]").forEach((el) => {
    el.addEventListener("click", () => {
      state.tab = "library";
      state.activePlaylistId = null;
      state.activeMixView = null;
      state.filter = el.getAttribute("data-sb-filter");
      state.renderedTrackLimit = 90;
      renderApp(true);
    });
  });
  sbSlot.querySelectorAll("[data-open-pl]").forEach((el) => {
    el.addEventListener("click", (e) => {
      if (e.target.closest("[data-del-pl]")) return;
      openPlaylist(el.getAttribute("data-open-pl"));
    });
  });
}

function renderDockSlot() {
  const dockSlot = document.getElementById("dockSlot");
  if (!dockSlot) return;
  dockSlot.innerHTML = renderPlayerDock();
  bindDockEvents(dockSlot);
  syncOverflowMarquees(dockSlot);
}

// True zero-flicker in-place dock update — never destroys DOM or flashes covers!
function updateDockInPlace() {
  const dockSlot = document.getElementById("dockSlot");
  const dock = dockSlot?.querySelector("#playerIslandDock");
  const cur = state.currentItem;
  const isRadio = Boolean(cur?.isRadio);
  const isVkTrack = Boolean(cur && !isRadio && isStreamProviderTrack(cur));
  const desiredMode = !cur ? "empty" : isRadio ? "radio" : isVkTrack ? "vk" : "local";
  if (!dock || dock.getAttribute("data-dock-mode") !== desiredMode) {
    renderDockSlot();
    return;
  }

  const titleEl = dock.querySelector("#dockTitle");
  const artistEl = dock.querySelector("#dockArtist");
  const nextTitle = cur ? (cur.title || "RuzTune") : "RuzTune";
  if (titleEl && titleEl.getAttribute("data-marquee-text") !== nextTitle) {
    titleEl.dataset.mqLast = "";
    applyMarqueeToElement(titleEl, nextTitle);
  }
  if (artistEl) {
    artistEl.textContent = cur ? (cur.artist || "") : "Выберите трек или радио";
    artistEl.classList.toggle("artist-link", Boolean(cur && !isRadio));
  }
  const lyrBtn = dock.querySelector("#btnDockLyrics");
  if (lyrBtn) lyrBtn.classList.toggle("active", Boolean(state.lyricsModalOpen || (state.desktopDrawerOpen && state.desktopNpTab === "lyrics")));
  const qBtn = dock.querySelector("#btnDockQueue");
  if (qBtn) qBtn.classList.toggle("active", Boolean(state.desktopDrawerOpen && state.desktopNpTab === "queue"));

  const nextCover = cur?.cover || "";
  const prevCover = dock.getAttribute("data-dock-cover") || "";
  const artBox = dock.querySelector("#dockArtBox");
  if (artBox && (nextCover !== prevCover || isRadio)) {
    dock.setAttribute("data-dock-cover", nextCover);
    artBox.style.background = isRadio && cur.accent ? cur.accent : "";
    if (nextCover) {
      const img = artBox.querySelector("img");
      if (img) {
        img.dataset.coverRetry = "0";
        img.setAttribute("data-cover-raw", nextCover);
        img.style.display = "";
        img.src = nextCover;
      } else {
        artBox.innerHTML = renderCoverImg(nextCover);
      }
    } else {
      artBox.innerHTML = isRadio ? SVG.radio : SVG.music;
    }
  }

  const playSvg = state.isPlaying ? SVG.pause : SVG.play;
  const btnPlay = dock.querySelector("#btnPlayPause");
  const mobPlay = dock.querySelector("#mobPlayPauseBtn");
  if (btnPlay && btnPlay.dataset.state !== String(state.isPlaying)) {
    btnPlay.dataset.state = String(state.isPlaying);
    btnPlay.innerHTML = playSvg;
  }
  if (mobPlay && mobPlay.dataset.state !== String(state.isPlaying)) {
    mobPlay.dataset.state = String(state.isPlaying);
    mobPlay.innerHTML = playSvg;
  }

  const shufBtn = dock.querySelector("#btnShuffle");
  if (shufBtn) shufBtn.classList.toggle("active", Boolean(state.settings.shuffle));
  const repBtn = dock.querySelector("#btnRepeat");
  if (repBtn) repBtn.classList.toggle("active", state.settings.repeat !== "off");

  if (cur && !isRadio) {
    const isLiked = isTrackLiked(cur);
    const likeBtn = dock.querySelector(".pi-left-actions [data-like-track]");
    if (likeBtn) {
      likeBtn.setAttribute("data-like-track", cur.id);
      if (likeBtn.classList.contains("liked") !== isLiked) {
        likeBtn.classList.toggle("liked", isLiked);
        likeBtn.innerHTML = isLiked ? SVG.heartFill : SVG.heart;
        likeBtn.title = isLiked ? "Убрать из избранного" : "В избранное";
      }
    }
    const isInMyVk = Boolean(isVkTrack && findInProviderLibrary(cur));
    const vkIcon = isInMyVk ? SVG.checkCurrent : SVG.plus;
    for (const sel of ["#dockVkToggleBtn", "#mobVkToggleBtn"]) {
      const vb = dock.querySelector(sel);
      if (vb) {
        vb.classList.toggle("in-vk", isInMyVk);
        if (vb.dataset.inVk !== String(isInMyVk)) {
          vb.dataset.inVk = String(isInMyVk);
          vb.innerHTML = vkIcon;
        }
        vb.title = isInMyVk ? "Убрать из моей медиатеки" : "Добавить в мою медиатеку";
      }
    }
    dock.querySelectorAll("[data-add-pl-track]").forEach((b) => b.setAttribute("data-add-pl-track", cur.id));
    dock.querySelectorAll("[data-del-track]").forEach((b) => b.setAttribute("data-del-track", cur.id));

    const pct = state.duration > 0 ? (state.currentTime / state.duration) * 100 : 0;
    const seek = dock.querySelector("#seekSlider");
    if (seek) {
      seek.value = String(pct);
      seek.style.background = `linear-gradient(90deg, var(--accent) ${pct}%, var(--bg-hover) ${pct}%)`;
    }
    const tCur = dock.querySelector("#timeCurrent");
    const tDur = dock.querySelector("#timeDuration");
    if (tCur) tCur.textContent = formatTime(state.currentTime);
    if (tDur) tDur.textContent = formatTime(state.duration);
    const miniProg = dock.querySelector("#miniProgressFill");
    if (miniProg) miniProg.style.width = `${pct}%`;
  } else if (isRadio) {
    const miniProg = dock.querySelector("#miniProgressFill");
    if (miniProg) miniProg.style.width = "100%";
  }

  const btnMute = dock.querySelector("#btnMute");
  if (btnMute) {
    const mutedNow = Boolean(state.muted || state.settings.volume === 0);
    if (btnMute.dataset.muted !== String(mutedNow)) {
      btnMute.dataset.muted = String(mutedNow);
      btnMute.innerHTML = mutedNow ? SVG.volumeMute : SVG.volume;
    }
  }
}

function patchMobileFullPlayerInPlace() {
  if (!state.fullPlayerOpen || mfpSkipLock) return;
  const el = document.getElementById("mobileFullPlayer");
  if (!el) return;
  const cur = state.currentItem;
  const isRadio = Boolean(cur?.isRadio);
  const renderedId = el.getAttribute("data-mfp-item-id") || "";
  const renderedRadio = el.getAttribute("data-mfp-radio") === "1";

  // Same track -> patch play/pause/like/vk/shuffle/repeat cleanly with ZERO DOM rebuild or image flash!
  if (renderedId === (cur?.id || "") && renderedRadio === isRadio && el.querySelector("#mfpPlayBtn")) {
    const playBtn = el.querySelector("#mfpPlayBtn");
    if (playBtn) playBtn.innerHTML = state.isPlaying ? SVG.pause : SVG.play;
    const sheetPlayBtn = el.querySelector("#mfpSheetPlayBtn");
    if (sheetPlayBtn) sheetPlayBtn.innerHTML = state.isPlaying ? SVG.pause : SVG.play;
    const curSlide = el.querySelector("#mfpSlideCur");
    if (curSlide) curSlide.classList.toggle("paused", !state.isPlaying);
    if (cur && !isRadio) {
      const isLiked = isTrackLiked(cur);
      const likeBtn = el.querySelector("#mfpLikeBtn");
      if (likeBtn) {
        likeBtn.classList.toggle("active", isLiked);
        likeBtn.innerHTML = isLiked ? SVG.heartFill : SVG.heart;
      }
      const isVkTrack = Boolean(isStreamProviderTrack(cur));
      const isInMyVk = Boolean(isVkTrack && findInProviderLibrary(cur));
      for (const sel of ["#mfpPrimaryAddBtn", "#mfpSheetAddBtn"]) {
        const addBtn = el.querySelector(sel);
        if (addBtn) {
          addBtn.classList.toggle("active", isInMyVk);
          addBtn.innerHTML = isVkTrack ? (isInMyVk ? SVG.checkCurrent : SVG.plus) : SVG.plus;
        }
      }
      const shufBtn = el.querySelector("#mfpShuffleBtn");
      if (shufBtn) shufBtn.classList.toggle("active", Boolean(state.settings.shuffle));
      const repBtn = el.querySelector("#mfpRepeatBtn");
      if (repBtn) {
        repBtn.classList.toggle("active", state.settings.repeat !== "off");
        const repLbl = state.settings.repeat === "one" ? "Повтор 1" : state.settings.repeat === "all" ? "Повтор все" : "Повтор";
        const sp = repBtn.querySelector("span");
        if (sp) sp.textContent = repLbl;
      }
    }
    el.querySelectorAll(".mfp-queue-item .eq-waves").forEach((eq) => {
      eq.classList.toggle("playing", state.isPlaying);
      eq.classList.toggle("paused", !state.isPlaying);
    });
    return;
  }
  renderMobileFullPlayer();
}

function bindDockEvents(dockSlot) {
  dockSlot.querySelectorAll("[data-like-track]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const tr = getAllTracksMap().get(btn.getAttribute("data-like-track")) || state.currentItem;
      if (tr) toggleFavorite(tr);
    });
  });
  dockSlot.querySelectorAll("[data-add-pl-track]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      state.addToPlTrackId = btn.getAttribute("data-add-pl-track");
      renderAddToPlaylistModal();
    });
  });
  dockSlot.querySelectorAll("[data-del-track]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const tr = getAllTracksMap().get(btn.getAttribute("data-del-track"));
      if (tr) handleDeleteTrack(tr);
    });
  });
  dockSlot.querySelector("#dockVkToggleBtn")?.addEventListener("click", (e) => {
    e.stopPropagation();
    if (state.currentItem) toggleTrackInVk(state.currentItem);
  });
  attachDislikeInteractions(dockSlot.querySelector("#dockDislikeBtn"), () => state.currentItem);
  dockSlot.querySelector("#mobVkToggleBtn")?.addEventListener("click", (e) => {
    e.stopPropagation();
    if (state.currentItem) toggleTrackInVk(state.currentItem);
  });
  dockSlot.querySelector("#mobPlayPauseBtn")?.addEventListener("click", (e) => {
    e.stopPropagation();
    togglePlayPause();
  });
  dockSlot.querySelector("#mobNextBtn")?.addEventListener("click", (e) => {
    e.stopPropagation();
    playNext(false);
  });
  dockSlot.querySelector("#playerIslandDock")?.addEventListener("click", (e) => {
    if (!mobileLayout()) return;
    if (e.target.closest("button, input")) return;
    openMobileFullPlayer();
  });

  dockSlot.querySelector("#btnPlayPause")?.addEventListener("click", () => togglePlayPause());
  dockSlot.querySelector("#btnNext")?.addEventListener("click", () => playNext(false));
  dockSlot.querySelector("#btnPrev")?.addEventListener("click", () => playPrev());
  dockSlot.querySelector("#btnShuffle")?.addEventListener("click", () => {
    state.settings.shuffle = !state.settings.shuffle;
    upcomingShuffleTrackId = null;
    persistSettings(true);
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
    prefetchUpcomingTracks(true);
  });
  dockSlot.querySelector("#btnRepeat")?.addEventListener("click", () => {
    const order = ["off", "all", "one"];
    state.settings.repeat = order[(order.indexOf(state.settings.repeat) + 1) % order.length];
    persistSettings(true);
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
    showToast(state.settings.repeat === "off" ? "Повтор выключен" : state.settings.repeat === "all" ? "Повтор списка" : "Повтор одного трека");
  });

  const seek = dockSlot.querySelector("#seekSlider");
  if (seek) seek.addEventListener("input", () => { if (state.duration > 0) seekToPosition((Number(seek.value) / 100) * state.duration); });

  const vol = dockSlot.querySelector("#volSlider");
  if (vol) {
    vol.addEventListener("input", () => {
      const v = Number(vol.value);
      state.settings.volume = v;
      state.muted = v === 0;
      audioEl.volume = v;
      if (isNativeIosAudio()) sendNativeIosAudio({ action: "volume", value: v });
      persistSettings(false);
    });
  }
  dockSlot.querySelector("#btnMute")?.addEventListener("click", () => {
    state.muted = !state.muted;
    const v = state.muted ? 0 : state.settings.volume;
    audioEl.volume = v;
    if (isNativeIosAudio()) sendNativeIosAudio({ action: "volume", value: v });
    updateDockInPlace();
  });
  dockSlot.querySelector("#btnDockLyrics")?.addEventListener("click", (e) => {
    e.stopPropagation();
    if (!state.currentItem || state.currentItem.isRadio) {
      showToast("Включите трек, чтобы посмотреть его текст");
      return;
    }
    if (!mobileLayout() && document.querySelector("#viewSlot .np-pane")) {
      toggleDesktopDrawer("lyrics");
    } else {
      openDesktopLyricsModal();
    }
  });
  dockSlot.querySelector("#btnDockQueue")?.addEventListener("click", (e) => {
    e.stopPropagation();
    toggleDesktopDrawer("queue");
  });
  dockSlot.querySelector("#dockArtist")?.addEventListener("click", (e) => {
    if (mobileLayout()) return;
    const cur = state.currentItem;
    if (!cur || cur.isRadio || !cur.artist) return;
    e.stopPropagation();
    handleArtistClick(cur.artist, cur.source || "");
  });
}

// Ultra-fast, zero-flicker update when playing/pausing/switching/liking tracks — NEVER destroys dock, track list, or covers!
function updatePlaybackUIOnly(opts = {}) {
  ensureLayoutSlots();
  updateDockInPlace();
  renderWebFloatingHud();
  if (!opts.skipFullPlayer && state.fullPlayerOpen) patchMobileFullPlayerInPlace();

  const cur = state.currentItem;
  const curId = cur && !cur.isRadio ? cur.id : null;
  const curRadioId = cur && cur.isRadio ? cur.id : null;

  // Hoist O(1) track map ONCE outside the loop (500x faster than rebuilding per row!)
  const allMap = getAllTracksMap();

  document.querySelectorAll("#viewSlot .track-row[data-play-track]").forEach((row) => {
    const id = row.getAttribute("data-play-track");
    const isCur = Boolean(curId && id === curId);
    const wasCur = row.classList.contains("is-playing");
    if (isCur !== wasCur || isCur) {
      row.classList.toggle("is-playing", isCur);
      const idxEl = row.querySelector(".tr-idx");
      if (idxEl) {
        idxEl.innerHTML = isCur ? renderEqWaves(state.isPlaying) : (row.getAttribute("data-row-num") || "");
      }
    }
    const tr = allMap.get(id);
    const likeBtn = row.querySelector("[data-like-track]");
    if (likeBtn) {
      const liked = tr ? isTrackLiked(tr) : state.likedIds.has(id);
      if (likeBtn.classList.contains("liked") !== liked) {
        likeBtn.classList.toggle("liked", liked);
        likeBtn.innerHTML = liked ? SVG.heartFill : SVG.heart;
        likeBtn.title = liked ? "Убрать из избранного" : "В избранное";
      }
    }
    const addBtn = row.querySelector("[data-add-pl-track]");
    if (addBtn) {
      const inProv = Boolean(tr && findInProviderLibrary(tr));
      if (addBtn.classList.contains("liked") !== inProv) {
        addBtn.classList.toggle("liked", inProv);
      }
    }
  });

  // Patch radio cards in place
  document.querySelectorAll("#viewSlot .radio-card[data-play-radio]").forEach((card) => {
    const id = card.getAttribute("data-play-radio");
    card.classList.toggle("is-playing", Boolean(curRadioId && id === curRadioId));
  });

  // Patch right Now Playing pane in place on desktop without blinking the cover on play/pause!
  updateRightNowPlayingPaneInPlace(false);
  if (state.lyricsModalOpen) renderLyricsModal();

  // Update liked chip / sidebar counts in place
  const likedCount = getDeduplicatedLikedCount();
  const sbLiked = document.querySelector('[data-sb-filter="liked"] .sb-count');
  if (sbLiked) sbLiked.textContent = String(likedCount);
  const chipLiked = document.querySelector('[data-filter="liked"]');
  if (chipLiked) chipLiked.textContent = `Мне нравится (${likedCount})`;
}

function renderApp(animateView = false) {
  applyThemeTokens();
  ensureLayoutSlots();
  syncTopBarActiveState();
  renderSidebarSlot();

  const viewSlot = document.getElementById("viewSlot");
  const prevPanelScroll = !animateView ? (viewSlot.querySelector(".glass-panel")?.scrollTop || 0) : 0;

  let viewHtml = "";
  if (state.tab === "library") viewHtml = renderLibraryView(animateView);
  else if (state.tab === "collections") viewHtml = renderCollectionsView(animateView);
  else if (state.tab === "search") viewHtml = renderSearchView(animateView);
  else if (state.tab === "playlists") viewHtml = renderPlaylistsView(animateView);
  else if (state.tab === "settings") viewHtml = renderSettingsView(animateView);
  else if (state.tab === "artist") viewHtml = renderArtistView(animateView);

  viewSlot.innerHTML = viewHtml;

  if (prevPanelScroll) {
    const panelEl = viewSlot.querySelector(".glass-panel");
    if (panelEl) panelEl.scrollTop = prevPanelScroll;
  }

  renderDockSlot();
  renderWebFloatingHud();
  if (state.fullPlayerOpen) renderMobileFullPlayer();
  bindViewEvents(viewSlot);
  attachTrackListObserver();
  syncOverflowMarquees(viewSlot);

  if (state.tab === "settings" && state.colorWheelOpen) {
    wheelController = mountColorWheel({
      initialHex: state.settings.accent,
      onChange: (hex) => {
        state.settings.dynamicAccent = false;
        state.dynamicCoverColor = null;
        state.settings.accent = hex;
        applyThemeTokens();
        const t = document.getElementById("hexTriggerText");
        if (t) t.textContent = hex;
        document.querySelectorAll("[data-preset-hex]").forEach((btn) => {
          const m = btn.getAttribute("data-preset-hex") === hex;
          btn.classList.toggle("active", m);
          btn.innerHTML = m ? SVG.check : "";
        });
      },
      onCommit: () => {
        persistSettings(true);
        pushNowPlayingToBackend(true);
      },
    });
  } else {
    wheelController = null;
  }
}

function bindViewEvents(viewSlot) {
  if (!viewSlot) return;

  // Smooth lag-free Dedicated Music Search input (never destroys input while typing!)
  const mSearch = viewSlot.querySelector("#musicSearchInput");
  if (mSearch) {
    mSearch.addEventListener("input", () => {
      const val = mSearch.value;
      state.searchQuery = val;
      const gInp = document.getElementById("globalSearchInput");
      if (gInp && gInp.value !== val) gInp.value = val;
      updateSearchResultsInPlace();
      clearTimeout(vkSearchTimer);
      vkSearchTimer = setTimeout(() => performMusicSearch(val), 320);
    });
    mSearch.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        clearTimeout(vkSearchTimer);
        performMusicSearch(mSearch.value);
        if (mobileLayout()) mSearch.blur();
      }
    });
    if (state.searchQuery.trim() && state.vkSearchResults.length === 0 && !state.vkSearching) {
      performMusicSearch(state.searchQuery);
    }
  }
  viewSlot.querySelector("#clearMusicSearchBtn")?.addEventListener("click", () => {
    state.searchQuery = "";
    state.vkSearchResults = [];
    state.vkSearching = false;
    const mInp = viewSlot.querySelector("#musicSearchInput");
    const gInp = document.getElementById("globalSearchInput");
    if (mInp) { mInp.value = ""; mInp.focus(); }
    if (gInp) gInp.value = "";
    updateSearchResultsInPlace();
  });

  viewSlot.querySelectorAll("[data-toggle-search-src]").forEach((chip) => {
    chip.addEventListener("click", () => {
      const id = chip.getAttribute("data-toggle-search-src");
      const has = state.searchSources.includes(id);
      if (has && state.searchSources.length === 1) return;
      state.searchSources = has
        ? state.searchSources.filter((s) => s !== id)
        : [...state.searchSources, id];
      chip.classList.toggle("active", state.searchSources.includes(id));
      if (state.searchQuery.trim()) {
        performMusicSearch(state.searchQuery);
      } else {
        updateSearchResultsInPlace();
      }
    });
  });

  // Yandex My Wave & SoundCloud Trends inside Collections
  viewSlot.querySelector("#playYmWaveBtn")?.addEventListener("click", () => {
    if (state.ymWave.length > 0) playTrack(state.ymWave[0], state.ymWave, true);
  });
  viewSlot.querySelector("#refreshYmWaveBtn")?.addEventListener("click", () => loadYandexWave(true));
  viewSlot.querySelectorAll("[data-play-ymwave]").forEach((row) => {
    row.addEventListener("click", (e) => {
      if (e.target.closest("button")) return;
      const tr = state.ymWave.find((t) => t.id === row.getAttribute("data-play-ymwave"));
      if (tr) playTrack(tr, state.ymWave, true);
    });
  });
  viewSlot.querySelector("#playScChartsBtn")?.addEventListener("click", () => {
    if (state.scCharts.length > 0) playTrack(state.scCharts[0], state.scCharts, false);
  });
  viewSlot.querySelectorAll("[data-play-scchart]").forEach((row) => {
    row.addEventListener("click", (e) => {
      if (e.target.closest("button")) return;
      const tr = state.scCharts.find((t) => t.id === row.getAttribute("data-play-scchart"));
      if (tr) playTrack(tr, state.scCharts, false);
    });
  });

  // Smooth lag-free Radio search & genre tags
  const rSearch = viewSlot.querySelector("#radioSearchInput");
  if (rSearch) {
    rSearch.addEventListener("input", () => {
      state.radioQuery = rSearch.value;
      viewSlot.querySelector("#clearRadioSearchBtn")?.classList.toggle("hidden", !state.radioQuery.length);
      clearTimeout(radioSearchTimer);
      radioSearchTimer = setTimeout(() => loadRadioStations(state.radioQuery, state.radioTag), 320);
    });
  }
  viewSlot.querySelector("#clearRadioSearchBtn")?.addEventListener("click", () => {
    state.radioQuery = "";
    const rInp = viewSlot.querySelector("#radioSearchInput");
    if (rInp) { rInp.value = ""; rInp.focus(); }
    viewSlot.querySelector("#clearRadioSearchBtn")?.classList.add("hidden");
    loadRadioStations("", state.radioTag);
  });
  viewSlot.querySelectorAll("[data-radio-tag]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.radioTag = btn.getAttribute("data-radio-tag");
      viewSlot.querySelectorAll("[data-radio-tag]").forEach((b) =>
        b.classList.toggle("active", b.getAttribute("data-radio-tag") === state.radioTag)
      );
      loadRadioStations(state.radioQuery, state.radioTag);
    });
  });
  viewSlot.querySelectorAll("[data-play-radio]").forEach((el) => {
    el.addEventListener("click", () => {
      const st = state.radioStations.find((s) => s.id === el.getAttribute("data-play-radio"));
      if (st) playRadioStation(st);
    });
  });

  // Mixes Tuning modal triggers ("Настроить" / "Настроить рекомендации >")
  for (const id of ["openMixTuneBtn", "openMixTuneBarBtn"]) {
    viewSlot.querySelector(`#${id}`)?.addEventListener("click", () => {
      state.mixPrefsDraft = { ...(state.settings.mixPrefs || DEFAULT_SETTINGS.mixPrefs) };
      state.mixPrefsModalOpen = true;
      renderMixPrefsModal();
    });
  }

  // Genres, Similar tracks, and Moods/Activities handlers
  viewSlot.querySelectorAll("[data-discover-genre]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const card = GENRE_CARDS.find((g) => g.id === btn.getAttribute("data-discover-genre"));
      if (card) openDiscoverSection("genre", card);
    });
  });
  viewSlot.querySelectorAll("[data-discover-mood]").forEach((cardEl) => {
    cardEl.addEventListener("click", () => {
      const card = MOOD_ACTIVITY_CARDS.find((m) => m.id === cardEl.getAttribute("data-discover-mood"));
      if (card) openDiscoverSection("mood", card);
    });
  });
  viewSlot.querySelectorAll("[data-play-similar]").forEach((row) => {
    row.addEventListener("click", (e) => {
      if (e.target.closest("button")) return;
      const id = row.getAttribute("data-play-similar");
      const list = state.mixes?.similar || [];
      const tr = list.find((t) => t.id === id);
      if (tr) playTrack(tr, list, true);
    });
  });
  viewSlot.querySelectorAll(".similar-row [data-add-pl-track]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      state.addToPlTrackId = btn.getAttribute("data-add-pl-track");
      renderAddToPlaylistModal();
    });
  });

  // Quick Access Tiles on Home ("Мне нравится" & "Вся коллекция")
  viewSlot.querySelector("#quickTileLikedBtn")?.addEventListener("click", () => {
    state.tab = "library";
    state.activePlaylistId = null;
    state.activeMixView = null;
    state.filter = "liked";
    state.renderedTrackLimit = 90;
    renderApp(true);
  });
  viewSlot.querySelector("#quickTileCollectionBtn")?.addEventListener("click", () => {
    state.tab = "library";
    state.activePlaylistId = null;
    state.activeMixView = null;
    state.filter = "all";
    state.renderedTrackLimit = 90;
    renderApp(true);
  });

  // Mixes actions (Hero & 5 Sections)
  viewSlot.querySelector("#playHeroMixBtn")?.addEventListener("click", () => {
    const tracks = state.mixes?.hero?.tracks || [];
    if (tracks.length > 0) {
      state.activeMixView = state.mixes.hero;
      playTrack(tracks[0], tracks, true);
    }
  });
  viewSlot.querySelector("#openHeroMixListBtn")?.addEventListener("click", () => {
    if (state.mixes?.hero?.tracks?.length > 0) {
      state.activeMixView = state.mixes.hero;
      state.activePlaylistId = null;
      state.tab = "library";
      state.renderedTrackLimit = 100;
      renderApp(true);
    }
  });
  viewSlot.querySelector("#saveHeroMixBtn")?.addEventListener("click", async () => {
    const tracks = state.mixes?.hero?.tracks || [];
    if (tracks.length === 0) return;
    const title = `Микс дня (${state.mixes.date})`;
    for (const t of tracks) state.likedTracksCache[t.id] = t;
    state.customPlaylists.unshift({
      id: `pl_mix_${Date.now()}`,
      title,
      trackIds: tracks.map((t) => t.id),
      source: "local",
    });
    await api.saveCustomPlaylists(state.customPlaylists).catch(() => {});
    showToast(`Плейлист «${title}» добавлен в вашу медиатеку!`);
    renderSidebarSlot();
  });
  for (const id of ["refreshMixBtn", "refreshMixSmallBtn"]) {
    viewSlot.querySelector(`#${id}`)?.addEventListener("click", () => loadDailyMixes(true));
  }

  viewSlot.querySelectorAll("[data-play-mix]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const id = btn.getAttribute("data-play-mix");
      const sec = (state.mixes?.sections || []).find((s) => s.id === id);
      if (sec && sec.tracks?.length > 0) {
        state.activeMixView = sec;
        playTrack(sec.tracks[0], sec.tracks, true);
      } else {
        showToast("Подключите любой музыкальный сервис или добавьте треки, чтобы слушать этот микс");
      }
    });
  });

  viewSlot.querySelectorAll("[data-open-mix]").forEach((card) => {
    card.addEventListener("click", (e) => {
      if (e.target.closest("[data-play-mix]")) return;
      const id = card.getAttribute("data-open-mix");
      const sec = (state.mixes?.sections || []).find((s) => s.id === id);
      if (sec && sec.tracks?.length > 0) {
        state.activeMixView = sec;
        state.activePlaylistId = null;
        state.tab = "library";
        state.renderedTrackLimit = 100;
        renderApp(true);
      } else {
        showToast("Подключите любой музыкальный сервис для загрузки треков этого раздела");
      }
    });
  });

  // Multi-source hub & Settings provider connect / logout / like sync
  for (const id of ["emptyVkConnectBtn", "mixVkLoginBtn", "searchVkBtn", "plVkBtn", "settingsVkConnectBtn"]) {
    viewSlot.querySelector(`#${id}`)?.addEventListener("click", () => {
      state.activeAuthProvider = null;
      state.vkModalOpen = true;
      state.vkError = "";
      renderVkModal();
    });
  }
  viewSlot.querySelectorAll("[data-settings-prov-connect]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.getAttribute("data-settings-prov-connect");
      state.activeAuthProvider = id;
      state.vkModalOpen = true;
      state.vkError = "";
      renderVkModal();
    });
  });
  viewSlot.querySelectorAll("[data-settings-prov-logout]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.getAttribute("data-settings-prov-logout");
      if (id === "vk") disconnectVk(false);
      else if (id === "yandex") disconnectYandex(false);
      else if (id === "youtube") disconnectYoutube(false);
      else if (id === "soundcloud") disconnectSoundcloud(false);
      else if (id === "spotify") disconnectSpotify(false);
    });
  });
  viewSlot.querySelector("#toggleSyncLikesBtn")?.addEventListener("click", () => {
    state.settings.syncLikes = !state.settings.syncLikes;
    persistSettings(true);
    renderApp(false);
    showToast(
      state.settings.syncLikes
        ? "Синхронизация лайков между сервисами включена"
        : "Синхронизация лайков выключена"
    );
  });
  viewSlot.querySelector("#refreshVkBtn")?.addEventListener("click", () => {
    if (state.vkToken) {
      showToast("Обновляем медиатеку VK...", 0);
      connectVkWithToken(state.vkToken, false);
    }
  });
  viewSlot.querySelector("#disconnectVkBtn")?.addEventListener("click", () => disconnectVk(false));
  viewSlot.querySelector("#switchVkAccountBtn")?.addEventListener("click", async () => {
    await disconnectVk(true);
    openVkLoginModalForSwitch();
  });

  // Shared folder actions inside Library / Playlist View
  for (const id of ["shareFolderInviteBtn", "emptyShareFolderBtn"]) {
    viewSlot.querySelector(`#${id}`)?.addEventListener("click", () => {
      if (state.activePlaylistId) {
        state.shareFolderModalPlId = state.activePlaylistId;
        renderShareFolderModal();
      }
    });
  }
  viewSlot.querySelector("#refreshSharedFolderBtn")?.addEventListener("click", () => {
    const pl = state.customPlaylists.find((p) => p.id === state.activePlaylistId && p.source === "shared");
    if (pl) syncSharedFolder(pl, false);
  });
  viewSlot.querySelector("#convertToSharedBtn")?.addEventListener("click", () => {
    const pl = state.customPlaylists.find((p) => p.id === state.activePlaylistId);
    if (pl) convertPlaylistToShared(pl);
  });

  // Add local audio
  for (const id of ["emptyAddFilesBtn", "libAddFilesBtn"]) {
    viewSlot.querySelector(`#${id}`)?.addEventListener("click", () => document.getElementById("audioFileInput").click());
  }

  // Create / delete playlists
  for (const id of ["createPlMainBtn", "emptyCreatePlBtn"]) {
    viewSlot.querySelector(`#${id}`)?.addEventListener("click", (e) => {
      e.stopPropagation();
      state.playlistModalOpen = true;
      renderPlaylistModal();
    });
  }
  viewSlot.querySelectorAll("[data-del-pl]").forEach((btn) => {
    btn.addEventListener("click", async (e) => {
      e.stopPropagation();
      const plId = btn.getAttribute("data-del-pl");
      state.customPlaylists = state.customPlaylists.filter((p) => p.id !== plId);
      delete state.sharedFolderTracks[plId];
      if (state.activePlaylistId === plId) state.activePlaylistId = null;
      await api.saveCustomPlaylists(state.customPlaylists).catch(() => {});
      showToast("Папка удалена из списка");
      renderApp(false);
    });
  });

  viewSlot.querySelectorAll("[data-open-pl]").forEach((el) => {
    el.addEventListener("click", (e) => {
      if (e.target.closest("[data-del-pl]")) return;
      openPlaylist(el.getAttribute("data-open-pl"));
    });
  });
  viewSlot.querySelector("#backFromPlBtn")?.addEventListener("click", () => {
    const wasMix = Boolean(state.activeMixView);
    state.activePlaylistId = null;
    state.activeMixView = null;
    state.renderedTrackLimit = 90;
    if (wasMix) state.tab = "collections";
    renderApp(true);
  });

  viewSlot.querySelectorAll("[data-filter]").forEach((el) => {
    el.addEventListener("click", () => {
      state.filter = el.getAttribute("data-filter");
      state.renderedTrackLimit = 90;
      renderApp(false);
    });
  });

  // Right pane quick download/play inside viewSlot
  // Right Now Playing pane (Queue | Lyrics switcher, Artist click, Download, Marquee)
  const npPane = viewSlot.querySelector(".np-pane");
  if (npPane) {
    const npQueue =
      state.tab === "search"
        ? getCombinedSearchTracks()
        : state.tab === "artist"
        ? state.artistView?.subview === "release"
          ? state.artistView.releaseTracks || []
          : state.artistView?.pages?.[state.artistView?.activeSource]?.popularTracks || []
        : getDisplayedTracks();
    bindRightNowPlayingPaneEvents(npPane, npQueue);
  }

  // Artist Page & Releases Sub-View handlers
  if (state.tab === "artist" && state.artistView) {
    const av = state.artistView;
    const page = av.pages?.[av.activeSource] || null;
    viewSlot.querySelector("#artistBackBtn")?.addEventListener("click", () => {
      if (state.artistHistory.length > 0) {
        const prev = state.artistHistory.pop();
        openArtistPage(prev.name, { source: prev.source, pushHistory: false });
      } else {
        state.tab = state.artistReturnTab || "library";
        state.artistView = null;
        renderApp(true);
      }
    });
    viewSlot.querySelector("#artistSubBackBtn")?.addEventListener("click", () => {
      av.subview = "main";
      av.activeRelease = null;
      renderApp(true);
    });
    viewSlot.querySelectorAll("[data-artist-switch-src]").forEach((pill) => {
      pill.addEventListener("click", () => {
        const src = pill.getAttribute("data-artist-switch-src");
        if (!src || src === av.activeSource || !av.pages?.[src]) return;
        av.activeSource = src;
        if (av.subview === "release") {
          av.subview = "main";
          av.activeRelease = null;
        }
        renderApp(true);
      });
    });
    viewSlot.querySelector("#artistSubscribeBtn")?.addEventListener("click", () => {
      if (page?.artist?.name) toggleArtistSubscription(page.artist.name);
    });
    viewSlot.querySelector("#artistPlayAllBtn")?.addEventListener("click", () => {
      const list = page?.popularTracks || [];
      if (list.length > 0) playTrack(list[0], list, false);
    });
    viewSlot.querySelector("#artistOpenPopularBtn")?.addEventListener("click", () => {
      av.subview = "popular";
      renderApp(true);
    });
    viewSlot.querySelector("#artistOpenReleasesBtn")?.addEventListener("click", () => {
      av.subview = "releases";
      renderApp(true);
    });
    viewSlot.querySelector("#artistLatestReleaseCard")?.addEventListener("click", () => {
      if (page?.latestRelease) openArtistRelease(page.latestRelease);
    });
    viewSlot.querySelectorAll("[data-open-release-grp]").forEach((card) => {
      card.addEventListener("click", () => {
        const grp = card.getAttribute("data-open-release-grp");
        const idx = Number(card.getAttribute("data-open-release-idx"));
        const arr = page?.[grp] || [];
        if (arr[idx]) openArtistRelease(arr[idx]);
      });
    });
    viewSlot.querySelectorAll("[data-open-similar-name]").forEach((card) => {
      card.addEventListener("click", () => {
        const nm = card.getAttribute("data-open-similar-name");
        const src = card.getAttribute("data-open-similar-src") || av.activeSource;
        const sid = card.getAttribute("data-open-similar-id") || "";
        if (nm) openArtistPage(nm, { preferredSource: src, artistId: sid });
      });
    });
    viewSlot.querySelector("#playReleaseAllBtn")?.addEventListener("click", () => {
      if (av.releaseTracks?.length > 0) playTrack(av.releaseTracks[0], av.releaseTracks, false);
    });
    viewSlot.querySelector("#shuffleReleaseBtn")?.addEventListener("click", () => {
      const list = av.releaseTracks || [];
      if (list.length > 0) {
        state.settings.shuffle = true;
        persistSettings(true);
        playTrack(list[Math.floor(Math.random() * list.length)], list, false);
      }
    });
    viewSlot.querySelector("#artistFallbackSearchBtn")?.addEventListener("click", () => {
      const q = av.queryName || "";
      state.tab = "search";
      state.searchQuery = q;
      renderApp(true);
      if (q) performMusicSearch(q);
    });
    viewSlot.querySelector("#artistOpenAuthBtn")?.addEventListener("click", () => {
      state.activeAuthProvider = null;
      state.vkModalOpen = true;
      state.vkError = "";
      renderVkModal();
    });
  }

  // Track rows: single delegated click handler per list (fast for 1,000+ track libraries)
  viewSlot.querySelectorAll(".track-list").forEach((listEl) => {
    listEl.addEventListener("click", (e) => {
      const artistBtn = e.target.closest("[data-open-artist]");
      if (artistBtn) {
        e.stopPropagation();
        const artistStr = artistBtn.getAttribute("data-open-artist") || "";
        const src = artistBtn.getAttribute("data-artist-src") || "";
        if (artistStr) handleArtistClick(artistStr, src);
        return;
      }
      const likeBtn = e.target.closest("[data-like-track]");
      if (likeBtn) {
        e.stopPropagation();
        const tr = getAllTracksMap().get(likeBtn.getAttribute("data-like-track"));
        if (tr) toggleFavorite(tr);
        return;
      }
      const dlBtn = e.target.closest("[data-dl-track]");
      if (dlBtn) {
        e.stopPropagation();
        const tr = getAllTracksMap().get(dlBtn.getAttribute("data-dl-track"));
        if (tr) downloadTrackToPC(tr);
        return;
      }
      const addPlBtn = e.target.closest("[data-add-pl-track]");
      if (addPlBtn) {
        e.stopPropagation();
        state.addToPlTrackId = addPlBtn.getAttribute("data-add-pl-track");
        renderAddToPlaylistModal();
        return;
      }
      const delBtn = e.target.closest("[data-del-track]");
      if (delBtn) {
        e.stopPropagation();
        const tr = getAllTracksMap().get(delBtn.getAttribute("data-del-track"));
        if (tr) handleDeleteTrack(tr);
        return;
      }
      if (e.target.closest("button")) return;
      const row = e.target.closest("[data-play-track]");
      if (!row) return;
      const id = row.getAttribute("data-play-track");
      const fromMix = row.getAttribute("data-from-mix") === "1";
      const list =
        state.tab === "search"
          ? getCombinedSearchTracks()
          : state.tab === "artist"
          ? state.artistView?.subview === "release"
            ? state.artistView.releaseTracks || []
            : state.artistView?.pages?.[state.artistView?.activeSource]?.popularTracks || []
          : getDisplayedTracks();
      const tr = list.find((t) => t.id === id) || getAllTracksMap().get(id);
      if (tr) playTrack(tr, list, fromMix);
    });
  });

  viewSlot.querySelector("#libPlayAllBtn")?.addEventListener("click", () => {
    const list = getDisplayedTracks();
    if (list.length > 0) playTrack(list[0], list, Boolean(state.activeMixView));
  });
  viewSlot.querySelector("#libShuffleBtn")?.addEventListener("click", () => {
    const list = getDisplayedTracks();
    if (list.length > 0) {
      state.settings.shuffle = true;
      persistSettings(true);
      playTrack(list[Math.floor(Math.random() * list.length)], list, Boolean(state.activeMixView));
    }
  });

  // Settings handlers
  viewSlot.querySelectorAll("[data-set-theme]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.settings.theme = btn.getAttribute("data-set-theme");
      persistSettings(true);
      renderApp(false);
    });
  });
  viewSlot.querySelectorAll("[data-preset-hex]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const hex = btn.getAttribute("data-preset-hex");
      state.settings.dynamicAccent = false;
      state.dynamicCoverColor = null;
      state.settings.accent = hex;
      persistSettings(true);
      pushNowPlayingToBackend(true);
      if (state.colorWheelOpen && wheelController) {
        wheelController.setHex(hex);
        const trig = document.getElementById("hexTriggerText");
        if (trig) trig.textContent = hex;
      } else renderApp(false);
    });
  });
  const toggleDynamicAccent = () => {
    state.settings.dynamicAccent = !state.settings.dynamicAccent;
    persistSettings(true);
    syncDynamicAccentForCurrentItem();
    renderApp(false);
    showToast(
      state.settings.dynamicAccent
        ? "Акцентный цвет теперь подстраивается под обложку играющего трека"
        : "Динамический цвет обложки выключен"
    );
  };
  viewSlot.querySelector("#dynamicAccentRow")?.addEventListener("click", (e) => {
    e.stopPropagation();
    toggleDynamicAccent();
  });
  const toggleAccentLogos = () => {
    state.settings.accentLogos = !state.settings.accentLogos;
    applyThemeTokens();
    persistSettings(true);
    renderApp(false);
    showToast(
      state.settings.accentLogos
        ? "Логотипы сервисов перекрашены в акцентный цвет"
        : "Возвращены оригинальные цвета логотипов"
    );
  };
  viewSlot.querySelector("#accentLogosRow")?.addEventListener("click", (e) => {
    e.stopPropagation();
    toggleAccentLogos();
  });
  viewSlot.querySelector("#hexTriggerBtn")?.addEventListener("click", (e) => {
    e.stopPropagation();
    state.colorWheelOpen = !state.colorWheelOpen;
    renderApp(false);
  });
  viewSlot.querySelector("#closeWheelBtn")?.addEventListener("click", (e) => {
    e.stopPropagation();
    state.colorWheelOpen = false;
    renderApp(false);
  });
  viewSlot.querySelector("#wheelPopover")?.addEventListener("click", (e) => e.stopPropagation());

  viewSlot.querySelector("#blurRange")?.addEventListener("input", (e) => {
    state.settings.blur = Number(e.target.value);
    const lbl = document.getElementById("blurValLabel");
    if (lbl) lbl.textContent = `${state.settings.blur}px`;
    applyThemeTokens();
    persistSettings(false);
  });
  viewSlot.querySelectorAll("[data-set-density]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.settings.density = btn.getAttribute("data-set-density");
      applyThemeTokens();
      persistSettings(true);
      renderApp(false);
      showToast(state.settings.density === "compact" ? "Включён компактный список треков" : "Включён обычный список треков", 1800);
    });
  });

  // Equalizer & Audio settings handlers (All Platforms!)
  viewSlot.querySelector("#toggleEqBtn")?.addEventListener("click", () => {
    if (!state.settings.eq) state.settings.eq = structuredClone(DEFAULT_SETTINGS.eq);
    state.settings.eq.enabled = !state.settings.eq.enabled;
    applyEqSettings();
    persistSettings(true);
    renderApp(false);
    showToast(state.settings.eq.enabled ? "Эквалайзер включён" : "Эквалайзер выключен", 1800);
  });
  viewSlot.querySelectorAll("[data-eq-preset]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const preset = EQ_PRESETS.find((p) => p.id === btn.getAttribute("data-eq-preset"));
      if (!preset) return;
      state.settings.eq = { enabled: true, preset: preset.id, bands: [...preset.bands] };
      applyEqSettings();
      persistSettings(true);
      renderApp(false);
      showToast(`Эквалайзер: ${preset.label}`, 1600);
    });
  });
  viewSlot.querySelectorAll("[data-eq-band]").forEach((slider) => {
    slider.addEventListener("input", () => {
      const idx = Number(slider.getAttribute("data-eq-band"));
      const val = Number(slider.value);
      if (!state.settings.eq) state.settings.eq = structuredClone(DEFAULT_SETTINGS.eq);
      state.settings.eq.enabled = true;
      state.settings.eq.preset = "custom";
      state.settings.eq.bands[idx] = val;
      const dbLbl = document.getElementById(`eqDb_${idx}`);
      if (dbLbl) dbLbl.textContent = `${val > 0 ? `+${val}` : val} дБ`;
      viewSlot.querySelectorAll("[data-eq-preset]").forEach((b) => b.classList.remove("active"));
      applyEqSettings();
      persistSettings(false);
    });
  });
  viewSlot.querySelectorAll("[data-set-rate]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.settings.playbackRate = Number(btn.getAttribute("data-set-rate")) || 1;
      applyPlaybackRate();
      persistSettings(true);
      renderApp(false);
      showToast(`Скорость: ${state.settings.playbackRate}×`, 1600);
    });
  });
  viewSlot.querySelectorAll("[data-set-sleep]").forEach((btn) => {
    btn.addEventListener("click", () => {
      setSleepTimer(Number(btn.getAttribute("data-set-sleep")) || 0);
    });
  });
  viewSlot.querySelector("#toggleSmoothFadeBtn")?.addEventListener("click", () => {
    state.settings.smoothFade = state.settings.smoothFade === false ? true : false;
    persistSettings(true);
    renderApp(false);
  });
  viewSlot.querySelectorAll("[data-remove-dislike]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const mode = btn.getAttribute("data-remove-dislike") || "track";
      const key = btn.getAttribute("data-dislike-key") || "";
      if (key) removeDislikeEntry(mode, key, false);
    });
  });
  viewSlot.querySelectorAll("[data-toggle-setting]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const k = btn.getAttribute("data-toggle-setting");
      if (k === "overlayEnabled" && state.isDesktop) {
        const nextVis = !state.settings.overlayEnabled;
        state.settings.overlayEnabled = nextVis;
        if (nextVis) api.showNativeHud().catch(() => {});
        else api.hideNativeHud().catch(() => {});
        renderApp(false);
        return;
      }
      state.settings[k] = !state.settings[k];
      persistSettings(true);
      renderApp(false);
    });
  });
  viewSlot.querySelectorAll("[data-set-pos]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.settings.overlayPos = Number(btn.getAttribute("data-set-pos"));
      persistSettings(true);
      renderApp(false);
    });
  });
  viewSlot.querySelectorAll("[data-set-osize]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.settings.overlaySize = btn.getAttribute("data-set-osize");
      persistSettings(true);
      renderApp(false);
    });
  });
  let hudOpSaveTimer = null;
  viewSlot.querySelector("#hudOpacityRange")?.addEventListener("input", (e) => {
    state.settings.overlayOpacity = Number(e.target.value);
    const l = document.getElementById("hudOpLabel");
    if (l) l.textContent = `${state.settings.overlayOpacity}%`;
    renderWebFloatingHud();
    clearTimeout(hudOpSaveTimer);
    hudOpSaveTimer = setTimeout(() => {
      api.saveSettings(state.settings).catch(() => {});
    }, 55);
  });
  viewSlot.querySelectorAll("[data-record-hk]").forEach((row) => {
    row.addEventListener("click", (e) => {
      e.stopPropagation();
      const key = row.getAttribute("data-record-hk");
      state.recordingHotkey = state.recordingHotkey === key ? null : key;
      renderApp(false);
    });
  });
  viewSlot.querySelector("#resetHotkeysBtn")?.addEventListener("click", (e) => {
    e.stopPropagation();
    state.settings.hotkeys = getDefaultHotkeys();
    state.recordingHotkey = null;
    persistSettings(true);
    renderApp(false);
    showToast(isMacPlatform() ? "Клавиши сброшены на стандартные для macOS" : "Горячие клавиши сброшены");
  });
  viewSlot.querySelector("#resetSettingsBtn")?.addEventListener("click", () => {
    state.settings = { ...structuredClone(DEFAULT_SETTINGS), hotkeys: getDefaultHotkeys() };
    state.colorWheelOpen = false;
    state.recordingHotkey = null;
    audioEl.volume = state.settings.volume;
    applyEqSettings();
    applyPlaybackRate();
    setSleepTimer(0);
    persistSettings(true);
    renderApp(false);
    showToast("Настройки сброшены по умолчанию");
  });
}

// ===== Global Events, Drag&Drop, Native Desktop Bridges & H+J Hotkey =====
document.getElementById("audioFileInput").addEventListener("change", (e) => {
  uploadAudioFilesToFolder(e.target.files);
  e.target.value = "";
});

const shellEl = document.getElementById("appShell");
window.addEventListener("dragover", (e) => { e.preventDefault(); shellEl.classList.add("drag-over"); });
window.addEventListener("dragleave", (e) => { if (e.relatedTarget === null) shellEl.classList.remove("drag-over"); });
window.addEventListener("drop", (e) => {
  e.preventDefault();
  shellEl.classList.remove("drag-over");
  if (e.dataTransfer?.files?.length) uploadAudioFilesToFolder(e.dataTransfer.files);
});

// Clicking outside closes color wheel / hotkey recording, NEVER closes HUD!
document.addEventListener("click", () => {
  let changed = false;
  if (state.colorWheelOpen) { state.colorWheelOpen = false; changed = true; }
  if (state.recordingHotkey) { state.recordingHotkey = null; changed = true; }
  if (changed) renderApp(false);
});

for (const [id, key, fn] of [
  ["vkModalBackdrop", "vkModalOpen", renderVkModal],
  ["playlistModalBackdrop", "playlistModalOpen", renderPlaylistModal],
  ["addToPlModalBackdrop", "addToPlTrackId", renderAddToPlaylistModal],
  ["mixPrefsModalBackdrop", "mixPrefsModalOpen", renderMixPrefsModal],
  ["shareFolderModalBackdrop", "shareFolderModalPlId", renderShareFolderModal],
]) {
  document.getElementById(id)?.addEventListener("click", (e) => {
    if (e.target.id === id) {
      state[key] = (key === "addToPlTrackId" || key === "shareFolderModalPlId") ? null : false;
      fn();
    }
  });
}

// Resilient cover image auto-recovery (prevents broken/missing avatars during fast scroll)
window.addEventListener(
  "error",
  (e) => {
    const img = e.target;
    if (!(img instanceof HTMLImageElement)) return;
    const raw = img.getAttribute("data-cover-raw");
    if (!raw) return;
    const attempt = Number(img.dataset.coverRetry || "0");
    if (attempt === 0 && /^https?:\/\//i.test(raw)) {
      img.dataset.coverRetry = "1";
      setTimeout(() => {
        if (img.isConnected) img.src = `/api/cover-proxy?url=${encodeURIComponent(raw)}`;
      }, 220);
    } else if (attempt === 1 && /^https?:\/\//i.test(raw)) {
      img.dataset.coverRetry = "2";
      setTimeout(() => {
        if (img.isConnected) img.src = `/api/cover-proxy?url=${encodeURIComponent(raw)}&r=1`;
      }, 950);
    } else {
      const parent = img.parentElement;
      if (parent && parent.classList.contains("tr-art")) {
        parent.innerHTML = SVG.music;
      } else {
        img.style.display = "none";
      }
    }
  },
  true
);

// Prevent pinch-zoom & double-tap zoom on mobile touchscreens
document.addEventListener("gesturestart", (e) => { if (mobileLayout()) e.preventDefault(); }, { passive: false });
document.addEventListener("gesturechange", (e) => { if (mobileLayout()) e.preventDefault(); }, { passive: false });
document.addEventListener(
  "touchmove",
  (e) => {
    if (mobileLayout() && e.touches && e.touches.length > 1) e.preventDefault();
  },
  { passive: false }
);

// Native Mobile Download completion notification
window.addEventListener("ruztune-download-done", (e) => {
  const d = e.detail || {};
  if (d.ok) {
    const loc = d.location ? ` (${d.location})` : "";
    showToast(`Скачано${loc}: ${d.filename || "трек"}`, 4200);
  } else {
    showToast(`Ошибка скачивания: ${d.error || "попробуйте снова"}`, 4200);
  }
});

// Native Rust Desktop & Mobile Event Bridges
window.addEventListener("ruztune-vk-token", (e) => {
  const token = e.detail?.token;
  if (token) connectVkWithToken(token, false);
});
window.addEventListener("ruztune-provider-auth", (e) => {
  const { provider, token, cookie } = e.detail || {};
  if (provider === "youtube" && (cookie || token)) {
    connectYoutube(cookie || "", token || "", false);
    return;
  }
  if (!token) return;
  if (provider === "yandex") connectYandex(token, false);
  else if (provider === "soundcloud") connectSoundcloud(token, false);
});

function handlePlayerCommand(e) {
  const { cmd, position } = e.detail || {};
  // Native media controls & background commands must act immediately (no rAF fade stall in background).
  if (cmd === "play") togglePlayPause(true);
  else if (cmd === "resume") resumePlayback(true);
  else if (cmd === "pause") pausePlayback(true);
  else if (cmd === "seek" && Number.isFinite(position)) {
    seekToPosition(position);
  }
  else if (cmd === "next") playNext(false);
  else if (cmd === "prev") playPrev(true);
  else if (cmd === "shuffle") {
    state.settings.shuffle = !state.settings.shuffle;
    persistSettings(true);
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
  } else if (cmd === "repeat") {
    const order = ["off", "all", "one"];
    state.settings.repeat = order[(order.indexOf(state.settings.repeat) + 1) % order.length];
    persistSettings(true);
    pushNowPlayingToBackend(true);
    updatePlaybackUIOnly();
  } else if (cmd === "toggle_vk") {
    if (state.currentItem) toggleTrackInVk(state.currentItem);
  } else if (cmd === "dislike") {
    if (state.currentItem && !state.currentItem.isRadio) applyDislike(state.currentItem, "track");
  }
}
window.addEventListener("ruztune-player-cmd", handlePlayerCommand);
window.addEventListener("ruztune-media-cmd", handlePlayerCommand);

async function listenForCommands() {
  while (true) {
    try {
      const response = await fetch("/api/player/cmd", { cache: "no-store" });
      if (!response.ok) throw new Error(response.status);
      const detail = await response.json();
      if (detail) window.dispatchEvent(new CustomEvent("ruztune-player-cmd", { detail }));
    } catch {
      await new Promise(resolve => setTimeout(resolve, 1500));
    }
  }
}

window.addEventListener("ruztune-hud-visible", (e) => {
  state.settings.overlayEnabled = Boolean(e.detail?.visible);
  if (state.tab === "settings") renderApp(false);
});

// Keyboard shortcuts (macOS ⌘/⌥/⌃/⇧ & Win/Linux) + fullscreen + 1-second hold H+J
const heldCodes = new Set();
let hjHoldTimer = null;
let hjTriggered = false;

function toggleAppFullscreen() {
  if (state.isDesktop) {
    api.toggleFullscreen().catch(() => {});
  } else if (document.fullscreenElement) {
    document.exitFullscreen().catch(() => {});
  } else {
    document.documentElement.requestFullscreen?.().catch(() => {});
  }
}

function eventToCombo(e) {
  if (["Control", "Shift", "Alt", "Meta", "OS", "AltGraph"].includes(e.key)) return null;
  if (
    ["ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight", "AltLeft", "AltRight", "MetaLeft", "MetaRight"].includes(
      e.code
    )
  ) {
    return null;
  }
  const parts = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey || Boolean(e.getModifierState?.("AltGraph"))) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Meta");
  const code = e.code === "NumpadEnter" ? "Enter" : e.code;
  parts.push(code);
  return parts.join("+");
}

window.addEventListener("keydown", (e) => {
  heldCodes.add(e.code);

  if (state.recordingHotkey) {
    e.preventDefault();
    if (e.key === "Escape") { state.recordingHotkey = null; renderApp(false); return; }
    const combo = eventToCombo(e);
    if (!combo) return;
    state.settings.hotkeys[state.recordingHotkey] = combo;
    state.recordingHotkey = null;
    persistSettings(true);
    renderApp(false);
    showToast(`Назначено: ${formatHotkeyLabel(combo)}`);
    return;
  }

  if (e.key === "Escape") {
    if (document.getElementById("dislikeMenuPopover")) { closeDislikeMenu(); return; }
    if (state.fullPlayerOpen) { closeMobileFullPlayer(); return; }
    if (state.mixPrefsModalOpen) { state.mixPrefsModalOpen = false; renderMixPrefsModal(); return; }
    if (state.colorWheelOpen) { state.colorWheelOpen = false; renderApp(false); }
    if (state.vkModalOpen) { state.vkModalOpen = false; renderVkModal(); }
    if (state.playlistModalOpen) { state.playlistModalOpen = false; renderPlaylistModal(); }
    if (state.shareFolderModalPlId) { state.shareFolderModalPlId = null; renderShareFolderModal(); }
    if (state.addToPlTrackId) { state.addToPlTrackId = null; renderAddToPlaylistModal(); }
    return;
  }

  const tag = (e.target && e.target.tagName) || "";
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;

  // 1-second hold H + J for HUD toggle (Windows desktop uses Rust global GetAsyncKeyState watcher; Linux, macOS & Web use JS)
  const rustHandlesHj = state.isDesktop && window.__RUZTUNE_PLATFORM__?.os === "windows";
  if (!mobileLayout() && !rustHandlesHj && heldCodes.has("KeyH") && heldCodes.has("KeyJ") && !hjHoldTimer && !hjTriggered) {
    hjHoldTimer = setTimeout(() => {
      hjHoldTimer = null;
      hjTriggered = true;
      toggleHudOverlay();
    }, 1000);
    return;
  }

  const combo = eventToCombo(e);
  if (!combo) return;
  const hk = { ...getDefaultHotkeys(), ...(state.settings.hotkeys || {}) };

  // Rebindable Fullscreen shortcut (defaults: ⌃ ⌘ F on macOS, Alt + Enter on Win/Linux)
  if (!mobileLayout() && combo === hk.fullscreen) {
    e.preventDefault();
    toggleAppFullscreen();
    return;
  }
  // Keep Right Alt + Enter (or Option + Enter) working as convenience fullscreen shortcut unless bound elsewhere
  const altHeld =
    e.altKey ||
    Boolean(e.getModifierState?.("AltGraph")) ||
    heldCodes.has("AltRight") ||
    heldCodes.has("AltLeft");
  if (
    !mobileLayout() &&
    altHeld &&
    (e.key === "Enter" || e.code === "Enter" || e.code === "NumpadEnter") &&
    ![hk.playPause, hk.nextTrack, hk.prevTrack, hk.toggleHud].includes(combo)
  ) {
    e.preventDefault();
    toggleAppFullscreen();
    return;
  }

  if (combo === hk.playPause) { e.preventDefault(); togglePlayPause(); }
  else if (combo === hk.nextTrack) { e.preventDefault(); playNext(false); }
  else if (combo === hk.prevTrack) { e.preventDefault(); playPrev(); }
  else if (combo === hk.toggleHud) { e.preventDefault(); toggleHudOverlay(); }
});

window.addEventListener("keyup", (e) => {
  heldCodes.delete(e.code);
  if (!heldCodes.has("KeyH") || !heldCodes.has("KeyJ")) {
    clearTimeout(hjHoldTimer);
    hjHoldTimer = null;
    hjTriggered = false;
  }
});

window.addEventListener("blur", () => {
  heldCodes.clear();
  clearTimeout(hjHoldTimer);
  hjHoldTimer = null;
  hjTriggered = false;
});

window.matchMedia("(prefers-color-scheme: light)").addEventListener("change", () => {
  if (state.settings.theme === "system") applyThemeTokens();
});

window.addEventListener("resize", () => {
  clearTimeout(marqueeResizeTimer);
  marqueeResizeTimer = setTimeout(() => {
    document.querySelectorAll("[data-marquee-text]").forEach((el) => {
      el.dataset.mqWidth = "";
    });
    syncOverflowMarquees(document);
  }, 150);
});

function renderUpdateModal() {
  const wrap = document.getElementById("updateModalBackdrop");
  if (!wrap) return;
  const info = state.updateNotice;
  if (!info || !info.updateAvailable) {
    wrap.classList.remove("open");
    wrap.setAttribute("aria-hidden", "true");
    wrap.innerHTML = "";
    return;
  }
  const latestVer = escapeHtml(info.latestVersion || "");
  const curVer = escapeHtml(info.currentVersion || "");
  const dlUrl = info.downloadUrl || "https://ruzzik-off.github.io/ruztune/#download";
  wrap.classList.add("open");
  wrap.setAttribute("aria-hidden", "false");
  wrap.innerHTML = `
    <div class="ios-modal update-modal" role="dialog" aria-modal="true">
      <div class="update-modal-badge">${SVG.sparkles}<span>Новая версия v${latestVer}</span></div>
      <div class="update-modal-title">Доступно обновление RuzTune</div>
      <p class="update-modal-desc">
        Рекомендуем обновить RuzTune${curVer ? ` с v${curVer}` : ""} до v${latestVer} — обновление исправляет критические ошибки и улучшает стабильность и работу приложения.
      </p>
      <div class="update-modal-actions">
        <button class="btn-lime" id="updateNowBtn" type="button" style="width:100%">${SVG.download}<span>Обновить</span></button>
        <div class="update-modal-sub-actions">
          <button class="btn-glass" id="updateHideBtn" type="button">Скрыть</button>
          <button class="btn-glass" id="updateNeverBtn" type="button">Не показывать</button>
        </div>
      </div>
    </div>
  `;
  wrap.querySelector("#updateNowBtn")?.addEventListener("click", async () => {
    state.updateNotice = null;
    renderUpdateModal();
    try {
      const res = await api.openVkUrl(dlUrl);
      if (!res?.opened) window.open(dlUrl, "_blank", "noopener,noreferrer");
    } catch {
      window.open(dlUrl, "_blank", "noopener,noreferrer");
    }
  });
  wrap.querySelector("#updateHideBtn")?.addEventListener("click", () => {
    state.updateNotice = null;
    renderUpdateModal();
  });
  wrap.querySelector("#updateNeverBtn")?.addEventListener("click", () => {
    state.settings.hideUpdateNotice = true;
    persistSettings(true);
    state.updateNotice = null;
    renderUpdateModal();
  });
  wrap.onclick = (e) => {
    if (e.target === wrap) {
      state.updateNotice = null;
      renderUpdateModal();
    }
  };
}

async function checkAppUpdateOnBoot() {
  if (state.settings.hideUpdateNotice) return;
  try {
    const info = await api.checkUpdate();
    if (info?.updateAvailable && !state.settings.hideUpdateNotice) {
      state.updateNotice = info;
      renderUpdateModal();
    }
  } catch {}
}

// ===== Bootstrap =====
async function init() {
  let savedProviders = {};
  try {
    const res = await api.getState();
    state.isDesktop = Boolean(res.desktop);
    state.commandQueue = Boolean(res.commandQueue);
    if (state.commandQueue) void listenForCommands();
    state.musicDir = res.musicDir || "";
    state.downloadsDir = res.downloadsDir || "";
    const saved = res.state || {};
    savedProviders = saved.providers || {};
    if (saved.settings) {
      const migratedTheme = saved.settings.theme === "system" ? "dark" : saved.settings.theme;
      const defHk = getDefaultHotkeys();
      const savedHk = saved.settings.hotkeys || {};
      const isLegacyWinOnMac =
        isMacPlatform() &&
        !savedHk.fullscreen &&
        savedHk.nextTrack === "Shift+ArrowRight" &&
        savedHk.prevTrack === "Shift+ArrowLeft" &&
        savedHk.toggleHud === "KeyH+KeyJ";
      state.settings = {
        ...structuredClone(DEFAULT_SETTINGS),
        ...saved.settings,
        theme: migratedTheme || "dark",
        eq: { ...DEFAULT_SETTINGS.eq, ...(saved.settings.eq || {}) },
        mixPrefs: { ...DEFAULT_SETTINGS.mixPrefs, ...(saved.settings.mixPrefs || {}) },
        hotkeys: isLegacyWinOnMac ? defHk : { ...defHk, ...savedHk },
      };
    } else {
      state.settings.hotkeys = getDefaultHotkeys();
    }
    state.vkToken = saved.vkToken || "";
    state.localTracks = saved.localTracks || [];
    state.customPlaylists = saved.customPlaylists || [];
    state.likedIds = new Set(saved.likedIds || []);
    state.likedTracksCache = saved.likedTracksCache || {};
    state.dislikes = {
      tracks: Array.isArray(saved.dislikes?.tracks) ? saved.dislikes.tracks : [],
      artists: Array.isArray(saved.dislikes?.artists) ? saved.dislikes.artists : [],
      similar: Array.isArray(saved.dislikes?.similar) ? saved.dislikes.similar : [],
    };
    _likedRevision++;
  } catch (err) {
    console.error("Init error:", err);
  }

  audioEl.volume = state.settings.volume;
  applyPlaybackRate();
  renderApp(true);
  loadRadioStations();
  loadSoundcloudCharts();

  const tasks = [];
  if (state.vkToken) tasks.push(connectVkWithToken(state.vkToken, true));
  if (savedProviders?.yandex?.token) tasks.push(connectYandex("", true));
  if (savedProviders?.youtube?.cookie || savedProviders?.youtube?.sapisid) tasks.push(connectYoutube("", "", true));
  if (savedProviders?.soundcloud?.oauthToken) tasks.push(connectSoundcloud("", true));
  if (savedProviders?.spotify?.refreshToken || savedProviders?.spotify?.accessToken) tasks.push(connectSpotify(true));
  if (tasks.length > 0) {
    Promise.allSettled(tasks).then(() => loadDailyMixes(false));
  } else {
    loadDailyMixes(false);
  }
  setTimeout(() => checkAppUpdateOnBoot(), 1800);
}

init();
