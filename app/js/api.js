// RuzTune Rust Backend API Client

async function jsonReq(url, options = {}) {
  const res = await fetch(url, {
    headers: { "Content-Type": "application/json", ...(options.headers || {}) },
    ...options,
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
  return data;
}

export const api = {
  getState: () => jsonReq("/api/state"),

  saveSettings: (settings) =>
    jsonReq("/api/state/settings", { method: "POST", body: JSON.stringify({ settings }) }),

  saveFavorite: (trackId, liked, trackMeta = null) =>
    jsonReq("/api/state/favorites", { method: "POST", body: JSON.stringify({ trackId, liked, trackMeta }) }),

  saveCustomPlaylists: (customPlaylists) =>
    jsonReq("/api/state/playlists", { method: "POST", body: JSON.stringify({ customPlaylists }) }),

  async uploadLocalAudio(file, duration = 0) {
    const res = await fetch("/api/local/upload", {
      method: "POST",
      headers: {
        "Content-Type": "application/octet-stream",
        "X-File-Name": encodeURIComponent(file.name),
        "X-Duration": String(Math.round(duration || 0)),
      },
      body: file,
    });
    const data = await res.json().catch(() => ({}));
    if (!res.ok) throw new Error(data.error || "Ошибка загрузки файла");
    return data.track;
  },

  updateLocalDuration: (trackId, duration) =>
    jsonReq("/api/local/duration", { method: "POST", body: JSON.stringify({ trackId, duration }) }),

  deleteLocalTrack: (trackId) =>
    jsonReq(`/api/local/tracks/${encodeURIComponent(trackId)}`, { method: "DELETE" }),

  connectVk: (token) =>
    jsonReq("/api/vk/connect", { method: "POST", body: JSON.stringify({ token }) }),

  disconnectVk: () => jsonReq("/api/vk/disconnect", { method: "POST", body: "{}" }),

  // Native VK ID Auth (QR / VK App & HTTP/2 Login + Password + 2FA — no Marusya)
  vkQrStart: () => jsonReq("/api/vk/auth/qr/start", { method: "POST", body: "{}" }),
  vkQrPoll: () => jsonReq("/api/vk/auth/qr/poll", { method: "POST", body: "{}" }),
  vkQrSubmitCode: (code) =>
    jsonReq("/api/vk/auth/qr/code", { method: "POST", body: JSON.stringify({ code }) }),
  vkQrCancel: () => jsonReq("/api/vk/auth/qr/cancel", { method: "POST", body: "{}" }),
  vkPasswordLogin: (payload) =>
    jsonReq("/api/vk/auth/password", { method: "POST", body: JSON.stringify(payload) }),
  openVkUrl: (url) =>
    jsonReq("/api/vk/open-url", { method: "POST", body: JSON.stringify({ url }) }),

  getVkPlaylistTracks: (token, ownerId, playlistId, accessKey = "") =>
    jsonReq("/api/vk/playlist_tracks", {
      method: "POST",
      body: JSON.stringify({ token, ownerId, playlistId, accessKey }),
    }),

  searchVkAudio: (token, q) =>
    jsonReq("/api/vk/search", { method: "POST", body: JSON.stringify({ token, q }) }),

  getDailyMixes: (token = "", forceRefresh = false, prefs = null) =>
    jsonReq("/api/vk/mixes", {
      method: "POST",
      body: JSON.stringify({ token, forceRefresh, ...(prefs ? { prefs } : {}) }),
    }),

  discoverVkSection: (token = "", payload = {}) =>
    jsonReq("/api/vk/discover", {
      method: "POST",
      body: JSON.stringify({ token, ...payload }),
    }),

  markMixPlayed: (trackId) =>
    jsonReq("/api/mix/played", { method: "POST", body: JSON.stringify({ trackId }) }),

  addVkTrack: (token, ownerId, audioId) =>
    jsonReq("/api/vk/audio/add", { method: "POST", body: JSON.stringify({ token, ownerId, audioId }) }),

  deleteVkTrack: (token, ownerId, audioId) =>
    jsonReq("/api/vk/audio/delete", { method: "POST", body: JSON.stringify({ token, ownerId, audioId }) }),

  getRadioStations: (q = "", tag = "") => {
    const p = new URLSearchParams();
    if (q) p.set("q", q);
    if (tag) p.set("tag", tag);
    return jsonReq(`/api/radio/stations?${p.toString()}`);
  },

  downloadSaveToDisk: (url, name, addToLibrary = false) =>
    jsonReq("/api/download/save", {
      method: "POST",
      body: JSON.stringify({ url, name, addToLibrary }),
    }),

  downloadMobile: (url, name) =>
    jsonReq("/api/mobile/download", {
      method: "POST",
      body: JSON.stringify({ url, name }),
    }),

  // Collaborative Shared Folders (Cloud Sync via Netlify Blobs)
  createSharedFolder: (title, creator = "", tracks = []) =>
    jsonReq("/api/shared/create", {
      method: "POST",
      body: JSON.stringify({ title, creator, tracks }),
    }),

  joinSharedFolder: (link, member = "", token = "") =>
    jsonReq("/api/shared/join", {
      method: "POST",
      body: JSON.stringify({ link, member, token }),
    }),

  fetchSharedFolder: (id, token = "") =>
    jsonReq("/api/shared/fetch", {
      method: "POST",
      body: JSON.stringify({ id, token }),
    }),

  addSharedFolderTrack: (id, track, addedBy = "") =>
    jsonReq("/api/shared/tracks/add", {
      method: "POST",
      body: JSON.stringify({ id, track, addedBy }),
    }),

  removeSharedFolderTrack: (id, key) =>
    jsonReq("/api/shared/tracks/remove", {
      method: "POST",
      body: JSON.stringify({ id, key }),
    }),

  // Native Desktop Bridges
  openNativeVkLogin: () => jsonReq("/api/desktop/vk-login", { method: "POST", body: "{}" }),
  toggleFullscreen: () => jsonReq("/api/desktop/fullscreen", { method: "POST", body: "{}" }),
  toggleNativeHud: () => jsonReq("/api/desktop/hud/toggle", { method: "POST", body: "{}" }),
  showNativeHud: () => jsonReq("/api/desktop/hud/show", { method: "POST", body: "{}" }),
  hideNativeHud: () => jsonReq("/api/desktop/hud/hide", { method: "POST", body: "{}" }),
  syncNowPlaying: (payload) =>
    jsonReq("/api/player/sync", { method: "POST", body: JSON.stringify(payload) }),
};
