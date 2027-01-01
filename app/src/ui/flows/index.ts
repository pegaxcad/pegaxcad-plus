import { CADASTRE_FLOWS } from "./cadastre";
import { DIG_FLOWS } from "./dig";
import { DIG_JOBS } from "./digjobs";
import { NETWORK_FLOWS } from "./network";
import { VOLUME_FLOWS } from "./volume";
import { ROAD_FLOWS } from "./road";
import { ROAD_JOBS } from "./roadjobs";
import { SECTION_FLOWS } from "./section";
import { LAYER_FLOWS } from "./layers";
import { POINT_FLOWS } from "./points";
import type { SiteFlow } from "./site";
import { SURFACE_FLOWS } from "./surface";
import { SURVEY_FLOWS } from "./survey";

/** Komut kimliği → akışı. Burada olmayan modül komutu penceresini (`jobs.tsx`) açar. */
export const FLOWS: Record<string, SiteFlow> = { ...LAYER_FLOWS, ...SURFACE_FLOWS, ...POINT_FLOWS, ...DIG_FLOWS, ...DIG_JOBS, ...SECTION_FLOWS, ...ROAD_FLOWS, ...ROAD_JOBS, ...NETWORK_FLOWS, ...VOLUME_FLOWS, ...SURVEY_FLOWS, ...CADASTRE_FLOWS };
