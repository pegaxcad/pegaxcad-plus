import { DIG_FLOWS } from "./dig";
import { NETWORK_FLOWS } from "./network";
import { VOLUME_FLOWS } from "./volume";
import { ROAD_FLOWS } from "./road";
import { SECTION_FLOWS } from "./section";
import { LAYER_FLOWS } from "./layers";
import { POINT_FLOWS } from "./points";
import type { SiteFlow } from "./site";
import { SURFACE_FLOWS } from "./surface";

/** Komut kimliği → akışı. Burada olmayan modül komutu penceresini açar. */
export const FLOWS: Record<string, SiteFlow> = { ...LAYER_FLOWS, ...SURFACE_FLOWS, ...POINT_FLOWS, ...DIG_FLOWS, ...SECTION_FLOWS, ...ROAD_FLOWS, ...NETWORK_FLOWS, ...VOLUME_FLOWS };
