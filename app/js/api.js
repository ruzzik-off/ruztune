// RuzTune Backend API Client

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
  checkUpdate: () => jsonReq("/api/app/update-check"),

  saveSettings: (settings) =>
    jsonReq("/api/state/settings", { method: "POST", body: JSON.stringify({ settings }) }),

  saveFavorite: (trackId, liked, trackMeta = null) =>
    jsonReq("/api/state/favorites", { method: "POST", body: JSON.stringify({ trackId, liked, trackMeta }) }),

  addDislike: (mode, track) =>
    jsonReq("/api/state/dislikes/add", { method: "POST", body: JSON.stringify({ mode, track }) }),

  removeDislike: (mode, key) =>
    jsonReq("/api/state/dislikes/remove", { method: "POST", body: JSON.stringify({ mode, key }) }),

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

  // Native VK ID Auth (QR / VK App / Side Window)
  vkQrStart: () => jsonReq("/api/vk/auth/qr/start", { method: "POST", body: "{}" }),
  vkQrPoll: () => jsonReq("/api/vk/auth/qr/poll", { method: "POST", body: "{}" }),
  vkQrSubmitCode: (code) =>
    jsonReq("/api/vk/auth/qr/code", { method: "POST", body: JSON.stringify({ code }) }),
  vkQrOpenWindow: () => jsonReq("/api/vk/auth/qr/open", { method: "POST", body: "{}" }),
  vkQrCancel: () => jsonReq("/api/vk/auth/qr/cancel", { method: "POST", body: "{}" }),
  openVkUrl: (url) =>
    jsonReq("/api/vk/open-url", { method: "POST", body: JSON.stringify({ url }) }),
  prefetchTrack: (url, cover = "") =>
    jsonReq("/api/media/prefetch", { method: "POST", body: JSON.stringify({ url: url || "", cover: cover || "" }) }),

  // Multi-source Unified Search, Synced Lyrics, Artists & Cross-Service Like Sync
  unifiedSearch: (q, sources = ["vk", "yandex", "youtube", "soundcloud", "spotify"], token = "") =>
    jsonReq("/api/search/unified", { method: "POST", body: JSON.stringify({ query: q, sources, token }) }),

  getLyrics: (payload) =>
    jsonReq("/api/lyrics", { method: "POST", body: JSON.stringify(payload) }),

  getArtistPage: (name, source = "", preferredSource = "", artistId = "") =>
    jsonReq("/api/artist/page", {
      method: "POST",
      body: JSON.stringify({ name, source, preferredSource, artistId }),
    }),

  getArtistReleaseTracks: (payload) =>
    jsonReq("/api/artist/release", { method: "POST", body: JSON.stringify(payload) }),

  getArtistAvatars: (names, preferredSource = "") =>
    jsonReq("/api/artist/avatars", {
      method: "POST",
      body: JSON.stringify({ names, preferredSource }),
    }),

  syncLike: (track, liked) =>
    jsonReq("/api/sync/like", { method: "POST", body: JSON.stringify({ track, liked }) }),

  // Yandex Music (Device Flow + WebView + My Wave + Library)
  yandexAuthStart: () => jsonReq("/api/yandex/auth/start", { method: "POST", body: "{}" }),
  yandexAuthOpen: () => jsonReq("/api/yandex/auth/open", { method: "POST", body: "{}" }),
  yandexAuthPoll: () => jsonReq("/api/yandex/auth/poll", { method: "POST", body: "{}" }),
  yandexAuthCancel: () => jsonReq("/api/yandex/auth/cancel", { method: "POST", body: "{}" }),
  yandexConnect: (token = "") =>
    jsonReq("/api/yandex/connect", { method: "POST", body: JSON.stringify({ token }) }),
  yandexDisconnect: () => jsonReq("/api/yandex/disconnect", { method: "POST", body: "{}" }),
  getYandexPlaylistTracks: (ownerUid, kind) =>
    jsonReq("/api/yandex/playlist_tracks", { method: "POST", body: JSON.stringify({ ownerUid, kind }) }),
  addYandexTrack: (trackId) =>
    jsonReq("/api/yandex/audio/add", { method: "POST", body: JSON.stringify({ trackId: String(trackId) }) }),
  deleteYandexTrack: (trackId) =>
    jsonReq("/api/yandex/audio/delete", { method: "POST", body: JSON.stringify({ trackId: String(trackId) }) }),
  getYandexWave: (refresh = false) =>
    jsonReq("/api/yandex/wave", { method: "POST", body: JSON.stringify({ refresh }) }),

  // SoundCloud (Native Login + Charts + Library)
  soundcloudAuthLogin: () => jsonReq("/api/soundcloud/auth/login", { method: "POST", body: "{}" }),
  soundcloudConnect: (oauthToken = "") =>
    jsonReq("/api/soundcloud/connect", { method: "POST", body: JSON.stringify({ oauthToken }) }),
  soundcloudDisconnect: () => jsonReq("/api/soundcloud/disconnect", { method: "POST", body: "{}" }),
  getSoundcloudPlaylistTracks: (playlistId) =>
    jsonReq("/api/soundcloud/playlist_tracks", { method: "POST", body: JSON.stringify({ playlistId: String(playlistId) }) }),
  addSoundcloudTrack: (trackId, trackMeta = null) =>
    jsonReq("/api/soundcloud/audio/add", {
      method: "POST",
      body: JSON.stringify({ trackId: String(trackId), ...(trackMeta ? { trackMeta } : {}) }),
    }),
  deleteSoundcloudTrack: (trackId) =>
    jsonReq("/api/soundcloud/audio/delete", { method: "POST", body: JSON.stringify({ trackId: String(trackId) }) }),
  getSoundcloudCharts: () => jsonReq("/api/soundcloud/charts"),

  // Spotify (OAuth PKCE + Premium / Free Smart Mode)
  spotifyAuthStart: (mode = "window") =>
    jsonReq("/api/spotify/auth/start", { method: "POST", body: JSON.stringify({ mode }) }),
  spotifyAuthPoll: () => jsonReq("/api/spotify/auth/poll", { method: "POST", body: "{}" }),
  spotifyAuthCancel: () => jsonReq("/api/spotify/auth/cancel", { method: "POST", body: "{}" }),
  spotifyConnect: () => jsonReq("/api/spotify/connect", { method: "POST", body: "{}" }),
  spotifyDisconnect: () => jsonReq("/api/spotify/disconnect", { method: "POST", body: "{}" }),
  getSpotifyPlaylistTracks: (playlistId) =>
    jsonReq("/api/spotify/playlist_tracks", { method: "POST", body: JSON.stringify({ playlistId: String(playlistId) }) }),
  addSpotifyTrack: (trackId) =>
    jsonReq("/api/spotify/audio/add", { method: "POST", body: JSON.stringify({ trackId: String(trackId) }) }),
  deleteSpotifyTrack: (trackId) =>
    jsonReq("/api/spotify/audio/delete", { method: "POST", body: JSON.stringify({ trackId: String(trackId) }) }),

  // YouTube Music (Embedded Login + Library + Playlists + Smart Audio Fallback)
  youtubeAuthLogin: () => jsonReq("/api/youtube/auth/login", { method: "POST", body: "{}" }),
  youtubeConnect: (cookie = "", sapisid = "") =>
    jsonReq("/api/youtube/connect", { method: "POST", body: JSON.stringify({ cookie, sapisid }) }),
  youtubeDisconnect: () => jsonReq("/api/youtube/disconnect", { method: "POST", body: "{}" }),
  getYoutubePlaylistTracks: (playlistId) =>
    jsonReq("/api/youtube/playlist_tracks", { method: "POST", body: JSON.stringify({ playlistId: String(playlistId) }) }),
  addYoutubeTrack: (videoId) =>
    jsonReq("/api/youtube/audio/add", { method: "POST", body: JSON.stringify({ videoId: String(videoId) }) }),
  deleteYoutubeTrack: (videoId) =>
    jsonReq("/api/youtube/audio/delete", { method: "POST", body: JSON.stringify({ videoId: String(videoId) }) }),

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
  toggleFullscreen: () => jsonReq("/api/desktop/fullscreen", { method: "POST", body: "{}" }),
  toggleNativeHud: () => jsonReq("/api/desktop/hud/toggle", { method: "POST", body: "{}" }),
  showNativeHud: () => jsonReq("/api/desktop/hud/show", { method: "POST", body: "{}" }),
  hideNativeHud: () => jsonReq("/api/desktop/hud/hide", { method: "POST", body: "{}" }),
  syncNowPlaying: (payload) =>
    jsonReq("/api/player/sync", { method: "POST", body: JSON.stringify(payload) }),
};
