// config.js — global runtime config, loaded before all ES modules
window.DELTARUNE_CONFIG = {
  // Remote asset base (GitHub raw / CDN)
  ASSETS_BASE_URL: "https://raw.githubusercontent.com/lauraayuchyntia-blip/deltarune-2-platforms/main/assets/",
  VERSION_URL:     "https://raw.githubusercontent.com/lauraayuchyntia-blip/deltarune-2-platforms/main/assets/version.json",
  MANIFEST_URL:    "https://raw.githubusercontent.com/lauraayuchyntia-blip/deltarune-2-platforms/main/assets/manifest.json",

  // Deployed web URL (GitHub Pages / custom domain)
  WEB_BASE_URL: "https://masiporigames.web.id/",

  // IndexedDB settings
  IDB_NAME:    "deltarune_assets",
  IDB_VERSION: 1,
  IDB_STORE:   "files",

  // localStorage key for save data
  SAVE_KEY: "deltarune_save_v1",

  // Battle canvas logical resolution (16:9)
  CANVAS_W: 1280,
  CANVAS_H: 720,

  // Fetch timeout ms
  FETCH_TIMEOUT: 8000,

  // Soul speed px/s
  SOUL_SPEED: 300,

  // TP max
  TP_MAX: 100,
};
