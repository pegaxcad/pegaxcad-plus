import { LAYER_FLOWS } from "./layers";
import type { SiteFlow } from "./site";
import { SURFACE_FLOWS } from "./surface";

/** Komut kimliği → akışı. Burada olmayan modül komutu penceresini açar. */
export const FLOWS: Record<string, SiteFlow> = { ...LAYER_FLOWS, ...SURFACE_FLOWS };
