// The places of the main screen's zones, from the window's size and what is
// open: the core keeps to the middle, shrinks with the window and moves aside
// for a card, a message or a window, so nothing covers anything.

import { unit } from "../design/scale";
import { fit, type Point, type Size } from "../function-window/place";
import type { FunctionBar } from "../protocol/FunctionBar";
import { SIZE } from "./core/paint";
import { type Link, linkLine } from "./links";

/** A function's window: none open, one in its place, or only windows the user moved. */
export type WindowState = "none" | "placed" | "moved";

/** What is on the screen, around the core. */
export interface Around {
  width: number;
  height: number;
  minimal: boolean;
  bar: FunctionBar;
  /** An approval card waits. */
  card: boolean;
  /** Whether a message is open. */
  notices: boolean;
  window: WindowState;
  /** Whether the turn has steps to list. */
  activity: boolean;
  /** The measured heights, 0 when not drawn: the two top corners, the messages and the card. */
  startHeight: number;
  cornerHeight: number;
  noticesHeight: number;
  cardHeight: number;
  /** The measured height of the entry with what shows over it, 0 when not drawn. */
  raised: number;
}

/** A column beside the core. */
export interface Column {
  shown: boolean;
  top: number;
  width: number;
  maxHeight: number;
}

export interface Places {
  /** The unit, in px. */
  unit: number;
  /** The inset of the side columns from the window's sides, past the bar of functions. */
  side: number;
  /** The widest the top right column may be. */
  info: number;
  /** Its inset from the window's margin, past a bar of functions on the right. */
  infoInset: number;
  /** The core's centre, top and scale. */
  core: { x: number; top: number; scale: number };
  /** The request and the answer, under the core. */
  talk: { left: number; top: number; width: number; bottom: number };
  /** The height the bottom bar takes, whatever shows over the entry. */
  foot: number;
  sources: Column;
  activity: Column;
  links: { left: Link | null; right: Link | null };
  /** A window in its place: `size` there, `movedSize` once the user moved it, whatever the messages. */
  window: { at: Point; size: Size; movedSize: Size };
  /** The messages: `room` of them at most. */
  notices: Column & { room: number };
  card: { width: number; bottom: number };
  /** The entry line's width. */
  entryWidth: number;
}

/** Under this window height, the columns hold less. */
export const LOW_HEIGHT = 760;
/** Under this window height, the messages wait while a card does. */
const CARD_ALONE_HEIGHT = 880;
/** Under this window width, a window beside the bar takes Activity's place. */
const NARROW_WIDTH = 1240;
/** Under this window width, windows are narrower. */
const MID_WIDTH = 1400;

/** The core's sizes at scale 1: the height it is given and its top margin. */
const CORE = { zone: 668, top: 100 } as const;
/** The top right column: its width, its floor, and the core's radius it keeps clear of. */
const INFO = { width: 270, min: 150, clear: 0.78 } as const;
/** The side columns' top at the core's scale 1. */
const SIDE_TOP = 196;
/** Messages shown when nothing narrows their room. */
const NOTICES_ROOM = 3;

export function places(around: Around): Places {
  const { minimal, card, notices, window } = around;
  // Before the screen has a size.
  const sized = around.width > 0 && around.height > 0;
  const width = sized ? around.width : 1440;
  const height = sized ? around.height : 900;
  const u = unit(width, height);
  const size = (value: number, floor: number): number => Math.max(floor, value * u);

  const low = height < LOW_HEIGHT;
  const hit = size(40, 34);
  const icon = size(18, 16);
  const gap = 12 * u;
  const edge = { x: 56 * u, y: 36 * u };
  const foot = edge.y + hit + gap;
  const side = edge.x - (hit - icon) / 2 + 4 * u + hit + gap;
  const infoInset = around.bar === "right" ? side - edge.x : 0;
  const cardWidth = size(384, 348);
  const windowWidth = size(width < MID_WIDTH ? 360 : 400, 320);
  const sideWidth = size(276, 228);
  const noticeWidth = size(340, 300);

  /** The room above the request's box, and the core's scale when nothing narrows it. */
  const below = (minimal ? 240 : low ? 300 : 323) * u;
  const room = height - below;
  const ratio = Math.min(width / 1440, height / 900);
  const freeScale = Math.min(Math.max(1, 1 + (ratio - 1) * 0.4), room / CORE.zone);

  const open = window !== "none" && !card;
  const windowLeft =
    open &&
    around.bar === "left" &&
    width - 2 * side - (notices ? noticeWidth + gap : 0) - windowWidth - gap >= 0.8 * SIZE * freeScale;
  const placed = open && window === "placed";
  const showActivity =
    !minimal &&
    around.activity &&
    !(placed && (!windowLeft || width < NARROW_WIDTH)) &&
    !(low && (card || notices)) &&
    !(card && notices);
  const showNotices = !(card && height < CARD_ALONE_HEIGHT);

  // What takes each side of the core, which moves or shrinks for it.
  const big = card
    ? cardWidth
    : placed && !windowLeft
      ? windowWidth
      : notices && showNotices
        ? noticeWidth
        : 0;
  const taken = big || (showActivity ? sideWidth : 0);
  const highest = width - side - (taken ? taken + gap : 0);
  const leftWindow = placed && windowLeft ? windowWidth : 0;
  const lowest = side + (leftWindow ? leftWindow + gap : 0);
  const scale = Math.max(0, Math.min(freeScale, (highest - lowest) / SIZE));
  const offset = Math.max(0, (room - CORE.zone * scale) / 2);
  const radius = (SIZE / 2) * scale;
  const half = Math.min((highest - lowest) / 2, big || leftWindow ? Math.max(radius, 200 * u) : radius);
  const x = minimal && !big ? width / 2 : Math.max(lowest + half, Math.min(width / 2, highest - half));
  const coreTop = CORE.top * scale + offset;

  const sideTop = SIDE_TOP * scale + offset;
  const corner = minimal || around.cornerHeight === 0 ? 0 : edge.y + around.cornerHeight;
  const start = around.startHeight === 0 ? 0 : edge.y + around.startHeight + gap;
  const leftTop = Math.max(sideTop, edge.y + hit, start);
  const rightTop = Math.max(sideTop, corner + gap);
  const floor = card && around.cardHeight > 0 ? height - (low ? 92 : 140) * u - around.cardHeight - gap : height - foot;
  // What is under the messages, a window or Activity, keeps half of their column.
  const windowUnder = placed && !windowLeft;
  const noticesRoom = Math.max(0, windowUnder || showActivity ? (height - foot - rightTop) / 2 : floor - rightTop);
  const noticesShownHeight = showNotices ? Math.min(around.noticesHeight, noticesRoom) : 0;
  const underNotices = rightTop + (noticesShownHeight > 0 ? noticesShownHeight + 8 * u : 0);

  const talkTop = Math.min(height - below, coreTop + 2 * radius + 40 * u);
  // Alone beside the core, the columns end above the request, which is wider than the gap between them.
  const columnEnd = talkTop - gap;

  const showSources = !minimal && !leftWindow && x - radius >= side + sideWidth + 4;
  const sources: Column = { shown: showSources, top: leftTop, width: sideWidth, maxHeight: Math.max(0, columnEnd - leftTop) };
  const activity: Column = {
    shown: showActivity,
    top: underNotices,
    width: sideWidth,
    // Beside a card or messages, the request is already narrowed past this column.
    maxHeight: Math.max(0, (big ? floor : Math.min(floor, columnEnd)) - underNotices),
  };

  const windowTop = windowLeft ? leftTop : underNotices;
  const sizeFrom = (top: number): Size =>
    fit({ width, height }, { width: windowWidth, height: height - foot - top });
  const windowSize = sizeFrom(windowTop);
  const talkWidth = Math.max(0, Math.min(840 * u, 2 * ((big ? highest : width - side) - x), 2 * (x - lowest)));

  // The measure is in whole px and `hit` is not: a fraction over is nothing.
  const above = Math.floor(Math.max(0, around.raised - hit));

  const line = { core: { x, top: coreTop, scale }, width, side, sideWidth, unit: u };
  return {
    unit: u,
    side,
    info: Math.min(INFO.width * u, Math.max(INFO.min, width - x - INFO.clear * radius - edge.x - infoInset - gap)),
    infoInset,
    core: { x, top: coreTop, scale },
    foot,
    talk: { left: x - talkWidth / 2, top: talkTop, width: talkWidth, bottom: foot + above },
    sources,
    activity,
    links: {
      left: showSources ? linkLine("left", { ...line, top: leftTop }) : null,
      right: showActivity && !notices ? linkLine("right", { ...line, top: rightTop }) : null,
    },
    // Whole px: the user's moves start from this corner, and it is what gets kept.
    window: {
      at: { x: Math.round(windowLeft ? side : width - side - windowSize.width), y: Math.round(windowTop) },
      size: windowSize,
      movedSize: sizeFrom(Math.max(sideTop, edge.y + hit)),
    },
    notices: {
      shown: showNotices,
      top: rightTop,
      width: noticeWidth,
      maxHeight: noticesRoom,
      room: low || card || windowUnder ? 1 : NOTICES_ROOM,
    },
    card: { width: cardWidth, bottom: (low ? 92 : 140) * u },
    entryWidth: Math.max(240, Math.min(0.26 * width, 380 * u)),
  };
}
