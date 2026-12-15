//  _____                                                                  _____
// ( ___ )                                                                ( ___ )
//  |   |~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|   |
//  |   |      ***** *     **                                              |   |
//  |   |   ******  **    **** *                                           |   |
//  |   |  **   *  * **    ****                                            |   |
//  |   | *    *  *  **    * *                                             |   |
//  |   |     *  *    **   *           ***    ***  **   ****       ****    |   |
//  |   |    ** **    **   *    ***   * ***  **** * **    ***  *  * **** * |   |
//  |   |    ** **     **  *   * ***     *** *****  **     ****  **  ****  |   |
//  |   |    ** **     **  *  *   ***     ***  **   **      **  ****       |   |
//  |   |    ** **      ** * **    ***     ***      **      **    ***      |   |
//  |   |    ** **      ** * ********     * ***     **      **      ***    |   |
//  |   |    *  **       *** *******     *   ***    **      **        ***  |   |
//  |   |       *        *** **         *     ***   **      **   ****  **  |   |
//  |   |   ****          ** ****    * *       *** * ******* ** * **** *   |   |
//  |   |  *  *****           ******* *         ***   *****   **   ****    |   |
//  |   | *     **             *****                                       |   |
//  |   | *                                                                |   |
//  |   |  **                                                              |   |
//  |___|~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|___|
// (_____)                                                                (_____)
//                                 Put your AIs in the same room

// What the interface knows, and how it asks the hub for more.

import { h, toast } from "./dom.js";
import { lens } from "./glass.js";

export const S = {
  data: null, // settings, agents, presence, chats and tunnel
  room: null,
  messages: [],
  view: "chat",
  panel: window.innerWidth > 1100 ? "tasks" : null,
  settingsTab: "General",
  offline: false,
  browser: false, // whether the chat's browser is showing
  page: null, // what it is showing
  browserAvailable: true,
  hidden: new Set(), // chats being deleted, while there is time to undo
  writing: new Map(), // what models have written of replies not sent yet, by AI
  repository: false, // whether the chat's folder is under git
};

/** Filled in by main.js, so views can ask for a redraw. */
export const app = { render: () => {}, update: () => {} };

export async function api(method, path, body) {
  const raw = body instanceof Blob;
  const response = await fetch(`/api${path}`, {
    method,
    headers: body === undefined || raw ? {} : { "Content-Type": "application/json" },
    body: body === undefined ? undefined : raw || typeof body === "string" ? body : JSON.stringify(body),
  });
  const value = await response.json().catch(() => null);
  if (!response.ok) throw new Error(value?.error || `Request failed (${response.status})`);
  return value;
}

/** Runs an action and shows what went wrong instead of failing silently. */
export async function attempt(action) {
  try {
    return await action();
  } catch (error) {
    toast(error.message, "close");
    return undefined;
  }
}

export const post = (path, body = {}) => attempt(() => api("POST", path, body));
export const put = (path, body = {}) => attempt(() => api("PUT", path, body));
export const del = (path) => attempt(() => api("DELETE", path));

export function agent(id) {
  return S.data?.agents.find((a) => a.id === id) || { id, name: "Removed AI", color: "#9092a9", client: "", role: "participant" };
}

export function presence(id) {
  return S.data?.presence.find((p) => p.id === id) || { present: false, status: "", calls_last_hour: 0, used: [] };
}

export function avatar(id, small, away) {
  const a = agent(id);
  const classes = ["avatar", small && "small", away && "away"].filter(Boolean).join(" ");
  const face = a.picture ? h("img", { src: a.picture, alt: "" }) : a.name[0].toUpperCase();
  return h("span", { class: classes, style: `--c:${a.color}`, title: a.name }, face);
}

const LIGHT = ["latte", "solarized", "github"];
export const THEME_ACCENT = "#e4e4e7";
const HEX = /^#[0-9a-f]{6}$/i;

/* How bright a colour looks, 0 to 1. */
function brightness(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  return 0.299 * r + 0.587 * g + 0.114 * b;
}

/* Liquid glass floats over a picture, or over a plain colour that sets whether
   its text is light or dark. */
function backdrop(p) {
  if (p.theme !== "glass" || p.backdrop === "colour") return { wall: "art", tone: "dark" };
  if (p.backdrop === "black") return { wall: "solid", colour: "#000000", tone: "dark" };
  if (p.backdrop === "white") return { wall: "solid", colour: "#f2f3f7", tone: "light" };
  if (!HEX.test(p.backdrop)) return { wall: "art", tone: "dark" };
  return { wall: "solid", colour: p.backdrop, tone: brightness(p.backdrop) > 0.6 ? "light" : "dark" };
}

export function applyAppearance() {
  const p = S.data.settings.appearance;
  const root = document.documentElement;
  const onOff = (value) => (value ? "on" : "off");
  const floor = backdrop(p);
  Object.assign(root.dataset, {
    theme: p.theme, corners: p.corners, density: p.density,
    bubbles: onOff(p.bubbles), times: onOff(p.timestamps), avatars: onOff(p.avatars), motion: onOff(p.motion),
    wall: floor.wall, tone: floor.tone,
  });
  if (floor.colour) root.style.setProperty("--wall", floor.colour);
  else root.style.removeProperty("--wall");
  root.dataset.scheme = LIGHT.includes(p.theme) || floor.tone === "light" ? "light" : "dark";
  // The first swatch means the theme's own accent; any other overrides it.
  const chosen = HEX.test(p.accent) && p.accent !== THEME_ACCENT;
  if (chosen) {
    root.style.setProperty("--accent", p.accent);
    root.style.setProperty("--on-accent", brightness(p.accent) > 0.6 ? "#0a0a0b" : "#ffffff");
  } else {
    root.style.removeProperty("--accent");
    root.style.removeProperty("--on-accent");
  }
  lens(p.theme === "glass");
  if (p.density === "comfortable" && /^1[2-8]$/.test(p.font)) root.style.setProperty("--text", `${p.font}px`);
  else root.style.removeProperty("--text");
}

export async function loadState() {
  S.data = await api("GET", "/state");
  S.data.rooms = S.data.rooms.filter((room) => !S.hidden.has(room.id));
  applyAppearance();
}

export async function loadRoom(id) {
  const { room, messages, repository } = await api("GET", `/rooms/${id}`);
  if (room.id !== S.room?.id) {
    S.page = null;
    S.writing.clear();
  }
  S.repository = repository;
  S.room = room;
  S.messages = messages;
}

export async function openRoom(id) {
  await loadRoom(id);
  S.view = "chat";
  localStorage.setItem("nexus.room", id);
  app.render();
}

export function go(view) {
  S.view = view;
  app.render();
}

export async function saveSettings(change) {
  const next = structuredClone(S.data.settings);
  change(next);
  S.data.settings = next;
  applyAppearance();
  app.update();
  await put("/settings", next);
}
