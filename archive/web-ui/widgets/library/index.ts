import "./library.css";
import type { LibWidget } from "./types";
import { WIDGETS as TIME } from "./time";
import { WIDGETS as SYSTEM } from "./system";
import { WIDGETS as PRODUCTIVITY } from "./productivity";
import { WIDGETS as INFO } from "./info";
import { WIDGETS as FUN } from "./fun";
import { WIDGETS as MEDIA } from "./media";

/** Every library widget, in gallery order. */
export const LIBRARY: LibWidget[] = [...TIME, ...SYSTEM, ...PRODUCTIVITY, ...INFO, ...MEDIA, ...FUN];

const byId = new Map(LIBRARY.map((w) => [w.id, w]));
export const libWidget = (id: string | undefined) => (id ? byId.get(id) : undefined);

export type { LibWidget, LibProps, LibCategory } from "./types";
