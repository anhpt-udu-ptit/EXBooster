export interface AppearanceSettings {
  wallpaperDataUrl: string | null;
  wallpaperName: string | null;
  blurPx: number;
  dimPct: number;
}

export const DEFAULT_APPEARANCE: AppearanceSettings = {
  wallpaperDataUrl: null,
  wallpaperName: null,
  blurPx: 16,
  dimPct: 55,
};

const STORAGE_KEY = "exbooster.appearance";
const MAX_WIDTH = 1920;
const MAX_HEIGHT = 1080;

function clamp(val: number, min: number, max: number, fallback: number): number {
  if (!Number.isFinite(val)) return fallback;
  return Math.min(max, Math.max(min, Math.round(val)));
}

export function loadAppearance(): AppearanceSettings {
  if (typeof window === "undefined") return DEFAULT_APPEARANCE;
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_APPEARANCE;
    const parsed = JSON.parse(raw) as Partial<AppearanceSettings>;
    return {
      wallpaperDataUrl:
        typeof parsed.wallpaperDataUrl === "string" &&
        parsed.wallpaperDataUrl.startsWith("data:image/")
          ? parsed.wallpaperDataUrl
          : null,
      wallpaperName:
        typeof parsed.wallpaperName === "string" ? parsed.wallpaperName : null,
      blurPx: clamp(
        Number(parsed.blurPx),
        0,
        40,
        DEFAULT_APPEARANCE.blurPx
      ),
      dimPct: clamp(
        Number(parsed.dimPct),
        20,
        85,
        DEFAULT_APPEARANCE.dimPct
      ),
    };
  } catch {
    return DEFAULT_APPEARANCE;
  }
}

export function saveAppearance(next: AppearanceSettings): boolean {
  if (typeof window === "undefined") return false;
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    return true;
  } catch {
    return false;
  }
}

export function fileToWallpaperDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const objectUrl = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      try {
        const scale = Math.min(
          1,
          MAX_WIDTH / Math.max(1, img.naturalWidth),
          MAX_HEIGHT / Math.max(1, img.naturalHeight)
        );
        const width = Math.max(1, Math.round(img.naturalWidth * scale));
        const height = Math.max(1, Math.round(img.naturalHeight * scale));
        const canvas = document.createElement("canvas");
        canvas.width = width;
        canvas.height = height;
        const ctx = canvas.getContext("2d");
        if (!ctx) {
          reject(new Error("Canvas 2D context unavailable"));
          return;
        }
        ctx.drawImage(img, 0, 0, width, height);
        const webp = canvas.toDataURL("image/webp", 0.84);
        if (webp.startsWith("data:image/webp")) {
          resolve(webp);
        } else {
          resolve(canvas.toDataURL("image/jpeg", 0.84));
        }
      } catch (err) {
        reject(err);
      } finally {
        URL.revokeObjectURL(objectUrl);
      }
    };
    img.onerror = () => {
      URL.revokeObjectURL(objectUrl);
      reject(new Error("Failed to decode image"));
    };
    img.src = objectUrl;
  });
}
