// Weather on Home (optional): Open-Meteo, free and without an API key.
//
// Where: a city typed in Settings wins (geocoded once, cached). Otherwise the
// place is found automatically: Windows location first (GPS / Wi-Fi, needs
// "Let desktop apps access your location"), else a rough guess from the IP
// address (GeoJS). Coordinates are rounded to ~1 km before they leave the PC
// (place name from BigDataCloud, forecast from Open-Meteo).

import type { IconName } from './icons';
import type { Lang } from './types';

/** How the place was found. */
export type PlaceSource = 'city' | 'windows' | 'ip';

export interface Place {
  /** Empty when no name could be looked up. */
  name: string;
  lat: number;
  lon: number;
  source: PlaceSource;
}

export interface WeatherNow {
  place: string;
  source: PlaceSource;
  temp: number;
  code: number;
  day: boolean;
  max: number;
  min: number;
  /** Highest chance of rain today (%). */
  rain: number;
  at: number;
}

const GEO_KEY = 'vizels.geo.';

function cacheGet(city: string): Place | null {
  try {
    const raw = localStorage.getItem(GEO_KEY + city.toLowerCase());
    return raw ? { ...(JSON.parse(raw) as Place), source: 'city' } : null;
  } catch {
    return null;
  }
}

function cachePut(city: string, p: Place) {
  try {
    localStorage.setItem(GEO_KEY + city.toLowerCase(), JSON.stringify(p));
  } catch {
    /* storage unavailable: just geocode again next time */
  }
}

export async function geocode(city: string, lang: Lang): Promise<Place | null> {
  const cached = cacheGet(city);
  if (cached) return cached;
  const url = `https://geocoding-api.open-meteo.com/v1/search?count=1&format=json&language=${lang}&name=${encodeURIComponent(city)}`;
  const res = await fetch(url);
  if (!res.ok) throw new Error(`geocode ${res.status}`);
  const body = (await res.json()) as { results?: { name: string; latitude: number; longitude: number }[] };
  const hit = body.results?.[0];
  if (!hit) return null;
  const place: Place = { name: hit.name, lat: hit.latitude, lon: hit.longitude, source: 'city' };
  cachePut(city, place);
  return place;
}

// ------------------------------------------------------------ automatic place

const AUTO_KEY = 'vizels.geo.auto';
const NAME_KEY = 'vizels.geo.name.';
/** An IP guess is reused this long (the IP rarely moves). */
const IP_TTL = 6 * 60 * 60_000;

/** ~1.1 km: plenty for weather, and no exact position leaves the PC. */
export function roundCoord(v: number): number {
  return Math.round(v * 100) / 100;
}

function store<T>(key: string, value: T) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    /* storage unavailable */
  }
}

function load<T>(key: string): T | null {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : null;
  } catch {
    return null;
  }
}

/** Forgets the automatic place (e.g. when the setting is switched back on). */
export function forgetAutoPlace() {
  try {
    localStorage.removeItem(AUTO_KEY);
  } catch {
    /* nothing to forget */
  }
}

/** Looks a town name up for coordinates; empty when unknown. */
export type NameLookup = (lat: number, lon: number, lang: Lang) => Promise<string>;

/**
 * Browser fallback. The installed app uses the Rust `place_name` command instead, because
 * BigDataCloud answers 503 to the webview's `tauri.localhost` origin (only dev's localhost works).
 */
const fetchName: NameLookup = async (lat, lon, lang) => {
  try {
    const res = await fetch(
      `https://api.bigdatacloud.net/data/reverse-geocode-client?latitude=${lat}&longitude=${lon}&localityLanguage=${lang}`,
    );
    if (!res.ok) return '';
    const b = (await res.json()) as { city?: string; locality?: string; principalSubdivision?: string };
    return (b.city || b.locality || b.principalSubdivision || '').trim();
  } catch {
    return '';
  }
};

/** Town name for coordinates (cached per ~1 km cell); empty when unknown. */
async function placeName(lat: number, lon: number, lang: Lang, lookup: NameLookup): Promise<string> {
  const key = `${NAME_KEY}${lang}.${lat},${lon}`;
  const cached = load<string>(key);
  if (cached) return cached;
  let name = '';
  try {
    name = (await lookup(lat, lon, lang)).trim();
  } catch {
    name = '';
  }
  if (name) store(key, name);
  return name;
}

/** Rough position from the public IP address. */
async function ipPosition(): Promise<[number, number] | null> {
  const res = await fetch('https://get.geojs.io/v1/ip/geo.json');
  if (!res.ok) throw new Error(`ip ${res.status}`);
  const b = (await res.json()) as { latitude?: string | number; longitude?: string | number };
  const lat = Number(b.latitude);
  const lon = Number(b.longitude);
  if (!Number.isFinite(lat) || !Number.isFinite(lon) || (lat === 0 && lon === 0)) return null;
  return [lat, lon];
}

/**
 * Finds the place automatically. `windows` asks Windows location services
 * (fails when location is off for desktop apps, or outside Windows).
 */
export async function locateAuto(
  lang: Lang,
  windows: () => Promise<[number, number]>,
  lookup: NameLookup = fetchName,
): Promise<Place | null> {
  let pos: [number, number] | null = null;
  let source: PlaceSource = 'windows';
  try {
    pos = await windows();
  } catch {
    pos = null;
  }
  if (!pos || !Number.isFinite(pos[0]) || !Number.isFinite(pos[1])) {
    source = 'ip';
    const cached = load<Place & { at: number }>(AUTO_KEY);
    if (cached && cached.source === 'ip' && Date.now() - cached.at < IP_TTL) {
      const name = cached.name || (await placeName(cached.lat, cached.lon, lang, lookup));
      return { name, lat: cached.lat, lon: cached.lon, source: 'ip' };
    }
    pos = await ipPosition();
    if (!pos) return null;
  }
  const lat = roundCoord(pos[0]);
  const lon = roundCoord(pos[1]);
  // The name lookup can fail for a moment; keep the name already known for this same spot meanwhile.
  const prev = load<Place & { at: number }>(AUTO_KEY);
  const known = prev && prev.lat === lat && prev.lon === lon ? prev.name : '';
  const place: Place = { name: (await placeName(lat, lon, lang, lookup)) || known, lat, lon, source };
  store(AUTO_KEY, { ...place, at: Date.now() });
  return place;
}

export async function fetchWeather(p: Place): Promise<WeatherNow> {
  const url =
    `https://api.open-meteo.com/v1/forecast?latitude=${p.lat}&longitude=${p.lon}` +
    '&current=temperature_2m,weather_code,is_day' +
    '&daily=temperature_2m_max,temperature_2m_min,precipitation_probability_max&forecast_days=1&timezone=auto';
  const res = await fetch(url);
  if (!res.ok) throw new Error(`weather ${res.status}`);
  const b = (await res.json()) as {
    current: { temperature_2m: number; weather_code: number; is_day: number };
    daily: { temperature_2m_max: number[]; temperature_2m_min: number[]; precipitation_probability_max?: (number | null)[] };
  };
  return {
    place: p.name,
    source: p.source,
    temp: Math.round(b.current.temperature_2m),
    code: b.current.weather_code,
    day: b.current.is_day === 1,
    max: Math.round(b.daily.temperature_2m_max[0]),
    min: Math.round(b.daily.temperature_2m_min[0]),
    rain: b.daily.precipitation_probability_max?.[0] ?? 0,
    at: Date.now(),
  };
}

/** WMO weather code → icon. */
export function weatherIcon(code: number, day: boolean): IconName {
  if (code === 0 || code === 1) return day ? 'sun' : 'moon';
  if (code === 2) return day ? 'cloudSun' : 'cloud';
  if (code === 3) return 'cloud';
  if (code === 45 || code === 48) return 'fog';
  if (code >= 95) return 'storm';
  if ((code >= 71 && code <= 77) || code === 85 || code === 86) return 'snow';
  return 'rain';
}

const LABELS: Record<Lang, [number[], string][]> = {
  id: [
    [[0], 'Cerah'],
    [[1, 2], 'Cerah berawan'],
    [[3], 'Berawan'],
    [[45, 48], 'Berkabut'],
    [[51, 53, 55, 56, 57], 'Gerimis'],
    [[61, 63, 65, 66, 67, 80, 81, 82], 'Hujan'],
    [[71, 73, 75, 77, 85, 86], 'Salju'],
    [[95, 96, 99], 'Badai petir'],
  ],
  en: [
    [[0], 'Clear'],
    [[1, 2], 'Partly cloudy'],
    [[3], 'Cloudy'],
    [[45, 48], 'Foggy'],
    [[51, 53, 55, 56, 57], 'Drizzle'],
    [[61, 63, 65, 66, 67, 80, 81, 82], 'Rain'],
    [[71, 73, 75, 77, 85, 86], 'Snow'],
    [[95, 96, 99], 'Thunderstorm'],
  ],
};

export function weatherLabel(code: number, lang: Lang): string {
  return LABELS[lang].find(([codes]) => codes.includes(code))?.[1] ?? '';
}
